<script setup lang="ts">
// The "Phones" card: the list of phones that may use this node, add, show the QR code again, remove. The link and the QR
// code live only while the dialog is open; closing the dialog clears them. Names are shown as plain text only.
import { computed, inject, nextTick, onMounted, ref, watch } from "vue";
import { api } from "../core/api.ts";
import { STORE_KEY } from "../core/store.ts";
import { writeClipboard } from "../common/clipboard.ts";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";
import { defaultHomeDeps } from "../home/home-actions.ts";
import { qrImageSrc } from "../home/invite/invite-actions.ts";
import { addPhone, getPhones, phoneErrorCode, phoneErrorText, phoneLink, removePhone, setPhoneMember } from "./phones-api.ts";
import type { Phone, PhoneLink } from "./phones-api.ts";
import { getPath } from "./settings-fields.ts";
import {
  PHONES_ADD, PHONES_CLOSE, PHONES_COPIED, PHONES_COPY, PHONES_COPY_FAILED, PHONES_DIALOG_TITLE, PHONES_EMPTY, PHONES_INTRO, PHONES_KEY_FILE,
  PHONES_LOADING, PHONES_NAME_LABEL, PHONES_NAME_MAX, PHONES_NAME_PLACEHOLDER, PHONES_NO_ADDRESS, PHONES_OFF, PHONES_PUBLIC, PHONES_QR_ALT,
  PHONES_REMOVE, PHONES_REMOVED, PHONES_SHOW_QR, PHONES_SOCKS_OFF, PHONES_STEPS, PHONES_TITLE, PHONES_TOWN_ACCESS, PHONES_TOWN_HINT,
} from "./phones-texts.ts";

const store = inject(STORE_KEY);
if (!store) throw new Error("PhonesCard: store not provided (STORE_KEY)");

// The values of the config file; they act after a node restart.
const enabled = computed(() => getPath(store.config, "shadowsocks.enabled") === true);
const socksOff = computed(() => getPath(store.config, "socks.enabled") === false);

const phones = ref<Phone[] | null>(null);
const fileBroken = ref(false);
const message = ref("");
const hint = ref(false);
const removed = ref(false);
const name = ref("");
const busy = ref(false);
// Changes after each switch change, so that the rows draw again and the switch shows the saved state.
const rows = ref(0);
// The secret part: set only while the dialog is open.
const shown = ref<{ name: string; link: string; src: string } | null>(null);
const copy = ref<"" | "done" | "failed">("");
const dialog = ref<HTMLDialogElement>();

function fail(err: unknown): void {
  if (phoneErrorCode(err) === "key_file") fileBroken.value = true;
  else message.value = phoneErrorText(err);
}

async function refresh(): Promise<void> {
  try {
    phones.value = await getPhones(api);
    fileBroken.value = false;
  } catch (err) {
    phones.value = null;
    fail(err);
  }
}

async function openDialog(res: PhoneLink): Promise<void> {
  hint.value = !res.link || !res.qr;
  if (!res.link || !res.qr) return;
  copy.value = "";
  shown.value = { name: res.name, link: res.link, src: qrImageSrc(res.qr) };
  await nextTick();
  const d = dialog.value;
  if (!d) return;
  if (typeof d.showModal === "function") d.showModal();
  else d.setAttribute("open", "");
}

function closeDialog(): void {
  dialog.value?.close();
  forget();
}

function forget(): void {
  shown.value = null;
  copy.value = "";
}

async function run(job: () => Promise<void>): Promise<void> {
  busy.value = true;
  message.value = "";
  hint.value = false;
  removed.value = false;
  try {
    await job();
  } catch (err) {
    fail(err);
  } finally {
    busy.value = false;
  }
}

const add = (): Promise<void> => run(async () => {
  const res = await addPhone(api, name.value.trim());
  name.value = "";
  await refresh();
  await openDialog(res);
});
const showAgain = (n: string): Promise<void> => run(async () => openDialog(await phoneLink(api, n)));
const remove = (n: string): Promise<void> => run(async () => {
  await removePhone(api, n);
  await refresh();
  removed.value = true;
});
const setMember = (n: string, on: boolean): Promise<void> => run(async () => {
  try {
    await setPhoneMember(api, n, on);
  } catch (err) {
    // The list stays on the page: the switch must show the saved state, so the error goes to the message line.
    message.value = phoneErrorText(err);
  } finally {
    await refresh();
    rows.value += 1;
  }
});
async function copyLink(): Promise<void> {
  if (!shown.value) return;
  copy.value = (await writeClipboard(defaultHomeDeps, shown.value.link)) ? "done" : "failed";
}

onMounted(() => enabled.value && refresh());
watch(enabled, (on) => (on ? refresh() : (phones.value = null)));
</script>

<template>
  <Card id="settings-phones-card" :title="PHONES_TITLE">
    <Stack gap="s">
      <p class="hint">{{ PHONES_INTRO }}</p>
      <p v-if="!enabled" id="phones-off" class="hint">{{ PHONES_OFF }}</p>
      <template v-else>
        <p id="phones-public" class="hint">{{ PHONES_PUBLIC }}</p>
        <p v-if="socksOff" id="phones-socks-off" class="hint hint-warn">{{ PHONES_SOCKS_OFF }}</p>
        <p v-if="fileBroken" id="phones-key-file" class="hint hint-warn">{{ PHONES_KEY_FILE }}</p>
        <template v-else>
          <p v-if="phones === null && !message" class="hint">{{ PHONES_LOADING }}</p>
          <p v-else-if="phones && !phones.length" class="hint">{{ PHONES_EMPTY }}</p>
          <ul v-if="phones && phones.length" id="phones-list" class="phones-list" role="list">
            <li v-for="p in phones" :key="p.name + ':' + rows" class="phones-item">
              <span class="phone-name">{{ p.name }}</span>
              <label class="toggle-inline phone-member" :title="PHONES_TOWN_HINT">
                <span class="toggle-inline-text">{{ PHONES_TOWN_ACCESS }}</span>
                <span class="toggle"><input type="checkbox" class="phone-member-toggle" :checked="p.member" :disabled="busy" @change="setMember(p.name, ($event.target as HTMLInputElement).checked)"><span class="toggle-track"></span></span>
              </label>
              <button type="button" class="btn phone-show" :disabled="busy" @click="showAgain(p.name)">{{ PHONES_SHOW_QR }}</button>
              <button type="button" class="btn btn-danger phone-remove" :disabled="busy" @click="remove(p.name)">{{ PHONES_REMOVE }}</button>
            </li>
          </ul>
        </template>
        <p v-if="phones && phones.length" id="phones-town-hint" class="hint">{{ PHONES_TOWN_HINT }}</p>
        <form class="row-inline" @submit.prevent="add">
          <input id="phones-name" v-model="name" type="text" class="input" :maxlength="PHONES_NAME_MAX" :aria-label="PHONES_NAME_LABEL" :placeholder="PHONES_NAME_PLACEHOLDER">
          <button type="submit" id="phones-add-btn" class="btn btn-primary" :disabled="busy || !name.trim()">{{ PHONES_ADD }}</button>
        </form>
        <p v-if="hint" id="phones-no-address" class="hint hint-warn">{{ PHONES_NO_ADDRESS }}</p>
        <p v-if="removed" id="phones-removed" class="hint">{{ PHONES_REMOVED }}</p>
        <p v-if="message" id="phones-error" class="hint hint-warn" role="alert">{{ message }}</p>
      </template>
    </Stack>
    <dialog v-if="shown" ref="dialog" id="phones-dialog" class="member-dialog" aria-labelledby="phones-dialog-title" @close="forget">
      <h2 id="phones-dialog-title" class="member-dialog-title">{{ PHONES_DIALOG_TITLE }}: {{ shown.name }}</h2>
      <ol class="invite-share-steps">
        <li v-for="step in PHONES_STEPS" :key="step">{{ step }}</li>
      </ol>
      <img id="phones-qr" class="invite-qr" :src="shown.src" :alt="PHONES_QR_ALT">
      <div class="btn-row">
        <button type="button" id="phones-copy" class="btn" @click="copyLink">{{ PHONES_COPY }}</button>
        <span v-if="copy" class="hint" role="status">{{ copy === "done" ? PHONES_COPIED : PHONES_COPY_FAILED }}</span>
      </div>
      <div class="dialog-actions">
        <button type="button" id="phones-close" class="btn btn-primary" @click="closeDialog">{{ PHONES_CLOSE }}</button>
      </div>
    </dialog>
  </Card>
</template>
