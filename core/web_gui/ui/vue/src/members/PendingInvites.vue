<script setup lang="ts">
// "Pending invites": the open invites of a managed network, for admins only. A label ("for whom") is an admin's note;
// the admin who made the invite edits it in place, for the others it is read-only. Any admin revokes any invite,
// after a question in the dialog of the parent (`ask`).
import Card from "../common/ui/Card.vue";
import { nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { api } from "../core/api.ts";
import { INVITE_SHARE_COPIED } from "../home/invite/invite-share-texts.ts";
import InviteShareDialog from "../home/invite/InviteShareDialog.vue";
import InviteShareIcon from "../home/invite/InviteShareIcon.vue";
import type { DialogSpec } from "./dialog-specs.ts";
import { getInvites, inviteErrorText, relabelInvite, revokeInvite } from "./invites-api.ts";
import type { OpenInvite } from "./invites-api.ts";
import { INVITES_COPY, INVITES_EMPTY, INVITES_REVOKE, INVITES_SAVE, INVITES_SHOW_QR, INVITES_TITLE, invitedBy, inviteOf, issuedAt, labelAria, revokeAria, revokeSpec } from "./invites-texts.ts";
import { useKeptInvite } from "./use-kept-invite.ts";
import { errorCode } from "./action-status.ts";

const props = defineProps<{ slot: string; meAdmin: boolean; ask: (spec: DialogSpec) => Promise<boolean>; refreshKey?: string | number; issueRevision?: number }>();

/** How often the shown list is read again: another admin can make an invite, and an old one expires. */
const REREAD_MS = 15_000;

const invites = ref<OpenInvite[]>([]);
const drafts = ref<Record<string, string>>({});
const errors = ref<Record<string, string>>({});
const loaded = ref(false);
const kept = useKeptInvite(() => props.slot);
const shareDialog = ref<InstanceType<typeof InviteShareDialog>>();

async function openWindow(opened: boolean, mode: "text" | "qr"): Promise<void> {
  if (!opened) return;
  await nextTick();
  shareDialog.value?.open(mode);
}

const showQr = async (i: OpenInvite): Promise<void> => openWindow(await kept.showQr(i), "qr");
const copyInvite = async (i: OpenInvite): Promise<void> => openWindow(await kept.copy(i), "text");

const draftOf = (i: OpenInvite): string => drafts.value[i.hash] ?? i.for_whom ?? "";
const dirty = (i: OpenInvite): boolean => draftOf(i).trim() !== (i.for_whom ?? "");
let loadRevision = 0;

async function load(): Promise<void> {
  const revision = ++loadRevision;
  if (!props.meAdmin) return;
  try {
    const reply = await getInvites(api, props.slot);
    if (revision === loadRevision) invites.value = reply ?? [];
  } catch {
    // Keep the last list if the read fails.
  }
  if (revision === loadRevision) loaded.value = true;
}

async function save(i: OpenInvite): Promise<void> {
  errors.value = { ...errors.value, [i.hash]: "" };
  try {
    invites.value = (await relabelInvite(api, props.slot, i.hash, draftOf(i))) ?? invites.value;
    loadRevision++; // A read that started before this answer has the old label.
    drafts.value = {};
  } catch (err) {
    errors.value = { ...errors.value, [i.hash]: inviteErrorText(err) };
  }
}

// The town is taken before the question: the answer of another town does not change the list on show.
async function revoke(i: OpenInvite): Promise<void> {
  const at = props.slot;
  if (!(await props.ask(revokeSpec(i.for_whom)))) return;
  errors.value = { ...errors.value, [i.hash]: "" };
  try {
    const list = await revokeInvite(api, at, i.hash);
    if (at !== props.slot) return;
    invites.value = list ?? invites.value;
    loadRevision++; // A read that started before this answer still has the invite.
  } catch (err) {
    if (at !== props.slot) return;
    errors.value = { ...errors.value, [i.hash]: inviteErrorText(err) };
    if (errorCode(err) === "not_found") await load();
  }
}

watch(() => [props.slot, props.meAdmin, props.refreshKey, props.issueRevision], load, { immediate: true });

let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => { timer = setInterval(load, REREAD_MS); });
onUnmounted(() => clearInterval(timer));
</script>

<template>
  <Card v-if="meAdmin" id="pending-invites" title-id="pending-invites-title" :title="INVITES_TITLE">
    <p v-if="loaded && invites.length === 0" class="hint" id="pending-invites-empty">{{ INVITES_EMPTY }}</p>
    <ul v-else class="peer-list" role="list">
      <li v-for="i in invites" :key="i.hash" class="peer-row invite-row" :data-invite="i.hash">
        <span class="peer-who">
          <form v-if="i.mine" class="invite-edit" @submit.prevent="save(i)">
            <input class="input" type="text" maxlength="64" :value="draftOf(i)" :placeholder="inviteOf(i.made_unix)" :aria-label="labelAria" @input="drafts[i.hash] = ($event.target as HTMLInputElement).value">
            <button v-if="dirty(i)" type="submit" class="btn btn-sm">{{ INVITES_SAVE }}</button>
          </form>
          <span v-else class="peer-name" :class="{ 'invite-unnamed': !i.for_whom }">{{ i.for_whom ?? inviteOf(i.made_unix) }}</span>
          <span v-if="errors[i.hash] || kept.failed.value[i.hash]" class="field-error-text" role="alert">{{ errors[i.hash] || kept.failed.value[i.hash] }}</span>
          <span v-if="i.kept" class="invite-share-links">
            <button type="button" class="invite-share-link" data-act="copy" @click="copyInvite(i)"><InviteShareIcon kind="copy" />{{ INVITES_COPY }}</button>
            <button type="button" class="invite-share-link" data-act="qr" @click="showQr(i)"><InviteShareIcon kind="qr" />{{ INVITES_SHOW_QR }}</button>
            <span v-if="kept.copied.value[i.hash]" class="hint" role="status">{{ INVITE_SHARE_COPIED }}</span>
          </span>
        </span>
        <span class="peer-meta">
          <time class="peer-line" :datetime="new Date(i.made_unix * 1000).toISOString()">{{ issuedAt(i.made_unix) }}</time>
          <span class="peer-line">{{ invitedBy(i.mine, i.issuer_name) }}</span>
          <button type="button" class="btn btn-sm" data-act="revoke" :aria-label="revokeAria(i.for_whom)" @click="revoke(i)">{{ INVITES_REVOKE }}</button>
        </span>
      </li>
    </ul>
    <InviteShareDialog ref="shareDialog" id-prefix="pending-" :text="kept.shown.value?.text ?? ''" :qr="kept.shown.value?.qr ?? ''" :name="kept.shown.value?.name ?? ''" warning="" @closed="kept.forget" />
  </Card>
</template>
