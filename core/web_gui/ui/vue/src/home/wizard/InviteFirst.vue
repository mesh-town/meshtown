<script setup lang="ts">
// The main button of the exit step for a lone creator: the same name and share dialogs as the "Invite a member" card (ids with the `first-` prefix: the card stays on the page).
import { inject, ref } from "vue";
import { STORE_KEY } from "../../core/store.ts";
import { HOME_INVITE_BTN } from "../home-card-texts.ts";
import InviteNameDialog from "../InviteNameDialog.vue";
import InviteShareDialog from "../InviteShareDialog.vue";
import { useInvite } from "../use-invite.ts";

const store = inject(STORE_KEY)!;
const { inviteText, inviteQr, busy, status, warning, request, forget } = useInvite(store);
const nameDialog = ref<InstanceType<typeof InviteNameDialog>>();
const shareDialog = ref<InstanceType<typeof InviteShareDialog>>();
const shareName = ref("");

async function invite(name: string): Promise<void> {
  shareName.value = name;
  if ((await request(name)) === "ready") shareDialog.value?.open();
}
</script>

<template>
  <div>
    <button type="button" class="btn btn-primary" id="first-invite-btn" :disabled="busy" @click="nameDialog?.open()">{{ HOME_INVITE_BTN }}</button>
    <InviteNameDialog ref="nameDialog" :slot="store.lead" @confirm="invite" />
    <InviteShareDialog ref="shareDialog" :text="inviteText" :qr="inviteQr" :name="shareName" :warning="warning" id-prefix="first-" @closed="forget" />
    <p class="hint" id="first-invite-status" role="status" :hidden="!status">{{ status }}</p>
  </div>
</template>
