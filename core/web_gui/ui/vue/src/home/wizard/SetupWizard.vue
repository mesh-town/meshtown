<script setup lang="ts">
// The step-by-step setup: a strip of steps, all the questions on one page, then the exit screen, Back / Next. The path and the answers live in `useWizard`.
import { computed, inject } from "vue";
import ButtonRow from "../../common/ui/ButtonRow.vue";
import Stack from "../../common/ui/Stack.vue";
import StepStrip from "../../common/ui/StepStrip.vue";
import { quotedNet } from "../../common/words.ts";
import { peersHash } from "../../shell/nav.ts";
import { STORE_KEY } from "../../core/store.ts";
import { inAppPage, inIosApp, inTvPage } from "../browser/browser-setup.ts";
import InviteCard from "../invite/InviteCard.vue";
import NodeNameField from "../NodeNameField.vue";
import {
  HOME_PHONE_TITLE, HOME_WIZARD_DONE, HOME_WIZARD_JOINED, HOME_WIZARD_JOINED_NOT_RUNNING, HOME_WIZARD_RESTART,
  HOME_WIZARD_STEP_CONNECT, HOME_WIZARD_STEP_CONNECT_TV, HOME_WIZARD_TITLE,
} from "../home-card-texts.ts";
import { useHomeContext } from "../use-home.ts";
import ChoicesScreen from "./ChoicesScreen.vue";
import StepExit from "./StepExit.vue";
import { isAlone } from "./alone.ts";
import StepJoin from "./StepJoin.vue";
import StepName from "./StepName.vue";
import { tunnelBranch } from "./wizard-steps.ts";
import { tunnelView } from "../tunnel-toggle.ts";
import { useWizard } from "./use-wizard.ts";
import { CHECK_URL, WIZ_BACK, WIZ_CHECK_BTN, WIZ_DEVICES_LEAD, WIZ_DEVICES_LINK, WIZ_FINISH, WIZ_FINISH_NO_VPN, WIZ_NEXT, WIZ_PROGRESS, WIZ_QUESTIONS, WIZ_SKIP } from "./wizard-texts.ts";
import Card from "../../common/ui/Card.vue";

const store = inject(STORE_KEY)!;
const { hasNet, networkLabel } = useHomeContext(store);
const w = useWizard(store);
const inApp = inAppPage();
const iosApp = inIosApp();
// A failed start: the network is saved but the node is not running, so the setup would point at nothing.
// The line after "Finish" points at the tab that shares ports; the app hides that tab.
const devicesHref = computed(() => peersHash(store.lead, "services"));
const startFailed = computed(() => hasNet.value && !!store.state?.node?.start_error);
const question = computed(() => (w.step.value === "join" ? "" : WIZ_QUESTIONS[w.step.value as "exit" | "connect" | "name"]));
const nextText = computed(() => (w.step.value === "name" ? WIZ_FINISH : ({ next: WIZ_NEXT, finish: WIZ_FINISH, done: HOME_WIZARD_DONE, skip: "" })[w.nav.value ?? "next"]));
// The name step: "Finish" saves the name first and closes the wizard only when the save worked.
async function onNext(): Promise<void> {
  if (w.step.value === "name") { if ((await w.saveName()) !== "failed") w.finish(); return; }
  if (w.nav.value === "next") w.goNext(); else w.finish();
}
// A lone creator on the exit step: the screen asks for the first member.
const aloneExit = computed(() => w.step.value === "exit" && isAlone(store.state));
// In the VPN branch, "Finish" without the VPN on is a quiet link: the main button there is "Turn on VPN".
const finishNoVpn = computed(() => w.nav.value === "finish" && tunnelBranch(w.ctx.value) && tunnelView(store.state)?.running !== true);
</script>

<template>
  <div class="card wizard-card" role="region" aria-labelledby="home-wizard-title">
    <h2 id="home-wizard-title">{{ HOME_WIZARD_TITLE }}</h2>
    <div v-if="startFailed" class="wizard-step failed">
      <h3>{{ HOME_WIZARD_JOINED_NOT_RUNNING }}</h3>
      <p id="wizard-start-restart" class="hint">{{ HOME_WIZARD_RESTART }}</p>
    </div>
    <template v-else>
      <div class="wizard-body"><div class="wizard-layout">
        <StepStrip id="wizard-strip" :steps="w.strip.value" :has-net="hasNet" @go="w.goStep" />
        <Stack gap="m" class="wizard-main">
          <p id="wizard-progress" class="sr-only wizard-progress">{{ WIZ_PROGRESS(w.progress.value.n, w.progress.value.m) }}</p>
          <p v-if="w.joined.value" id="wizard-joined" class="wizard-joined">{{ HOME_WIZARD_JOINED }}{{ quotedNet(networkLabel) }}</p>
          <Stack gap="m" id="wizard-screen" :data-step="w.screen.value">
            <ChoicesScreen v-if="w.screen.value === 'choices'" :w="w" />
            <template v-else>
              <h3 v-if="w.step.value !== 'join' && !aloneExit" id="wizard-q" class="wizard-q" tabindex="-1">{{ question }}</h3>
              <StepJoin v-if="w.step.value === 'join'" />
              <StepExit v-else-if="w.step.value === 'exit'" :in-app="inApp" @skip="w.goNext" />
              <StepName v-else-if="w.step.value === 'name'" @enter="w.nameEmpty.value || onNext()" />
              <p v-else-if="w.step.value === 'connect'" id="wizard-connect-step" class="wizard-connect-step">{{ inTvPage() ? HOME_WIZARD_STEP_CONNECT_TV : HOME_WIZARD_STEP_CONNECT }}</p>
            </template>
          </Stack>
          <ButtonRow v-if="w.step.value !== 'join' && (w.back.value || w.nav.value)" class="wizard-nav">
            <button v-if="w.back.value" type="button" class="link-more" id="wizard-back" @click="w.goBack"><span aria-hidden="true">←</span> {{ WIZ_BACK }}</button>
            <a v-if="w.nav.value === 'finish' && w.step.value === 'guide'" id="wizard-check-browser" class="btn" :href="CHECK_URL" target="_blank" rel="noopener">{{ WIZ_CHECK_BTN }}</a>
            <button v-if="w.nav.value === 'skip'" type="button" id="wizard-skip" class="link-more ui-push-end" @click="w.skip">{{ WIZ_SKIP }}</button>
            <button v-else-if="finishNoVpn" type="button" class="link-more" id="wizard-finish-novpn" @click="w.finish()">{{ WIZ_FINISH_NO_VPN }}</button>
            <button v-else-if="w.nav.value && !aloneExit" type="button" class="btn btn-primary ui-push-end" id="wizard-next" :disabled="w.nameEmpty.value" @click="onNext">{{ nextText }}</button>
          </ButtonRow>
          <p v-if="w.nav.value === 'finish' && !inApp" id="wizard-devices" class="hint">{{ WIZ_DEVICES_LEAD }}<a id="wizard-devices-link" :href="devicesHref">{{ WIZ_DEVICES_LINK }}</a>.</p>
        </Stack>
      </div></div>
    </template>
  </div>
  <Card v-if="inApp && hasNet && !(iosApp && w.step.value === 'name')" id="home-phone-card" title-id="home-phone-title" :title="HOME_PHONE_TITLE">
    <NodeNameField with-save />
  </Card>
  <InviteCard v-if="hasNet && !aloneExit" quiet />
</template>
