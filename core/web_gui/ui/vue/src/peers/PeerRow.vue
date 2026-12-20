<script setup lang="ts">
// One row of the member list: the name and id, the connection, the main action and (with a member list) the
// badge, extra lines and the "⋯" menu. Only reports what was chosen; the parent acts.
import { computed } from "vue";
import type { NodeState, PeerInfo } from "../core/api-types.ts";
import { EXIT_VIA_HIM, peerName } from "../common/words.ts";
import MemberMenu from "../members/MemberMenu.vue";
import { ACTION_UNBLOCK, unblockAria } from "../members/members-texts.ts";
import type { MemberRow, MembersReply } from "../members/members-types.ts";
import { managedFacts, menuItems, rowDecor } from "../members/members-view.ts";
import { PEERS_DETAILS, PEERS_TRAFFIC_TITLE } from "./peers-texts.ts";
import { peerTrafficText } from "./traffic-view.ts";
import { invitedAsText, PEERS_ADMIN_BADGE, PEERS_CHOSEN_OK, PEERS_EDIT, PEERS_OLDER, PEERS_OVERLOADED_BADGE, PEERS_REFUSED, PEERS_YOU_PREFIX, peersChosenDownText } from "./peers-texts.ts";
import { countryCell, olderMark, olderTitle, peerAction, overloadTitle, peerDotClass, peerDotTitle, peerMetaText, versionText } from "./peers-view.ts";

const props = defineProps<{ peer: PeerInfo; state: NodeState; chosen: string[]; member?: MemberRow | null; me?: string; list?: MembersReply | null }>();
const emit = defineEmits<{ (e: "exit-via", idFull: string): void; (e: "member-pick", key: string, idFull: string): void }>();

// "Rename" opens This computer of the town (the name field) instead of following the link.
function onRename(e: Event): void {
  e.preventDefault();
  emit("member-pick", "rename", props.peer.id_full);
}

const clients = computed(() => props.state.exit?.clients || []);
const decor = computed(() => rowDecor(props.peer, props.member, props.me || ""));
const items = computed(() => (props.member ? menuItems(props.member, managedFacts(props.state.network, props.list, props.me || "")) : []));
const action = computed(() => peerAction(props.peer, props.chosen, !!(props.member && props.member.blocked_by_me)));
const meta = computed(() => peerMetaText(props.peer, props.state));
const trafficText = computed(() => peerTrafficText(props.peer));
const fullId = computed(() => (props.peer.self && props.state.node.id_full) || "");
const hasDetails = computed(() => !!(props.peer.id || fullId.value || versionText(props.peer) || trafficText.value));
const busyTitle = computed(() => overloadTitle(props.peer));
const name = computed(() => peerName(props.peer));
const isAdmin = computed(() => props.peer.role === "admin" || props.member?.admin === true);
const invitedAs = computed(() => invitedAsText(name.value, props.member?.invited_as));
const rowTitle = computed(() => (props.peer.self && props.state.node.id_full) || undefined);
</script>

<template>
  <li class="peer-row peer-cols" :class="{ 'peer-self': peer.self }" :title="rowTitle">
    <span class="dot" :class="peerDotClass(peer, chosen, clients)" :title="peerDotTitle(peer, chosen, clients) || undefined" aria-hidden="true"></span>
    <span class="peer-who"><span class="peer-name">{{ peer.self ? PEERS_YOU_PREFIX : "" }}{{ name }}</span><span v-if="isAdmin" class="peer-badge badge-admin">{{ PEERS_ADMIN_BADGE }}</span><span v-if="busyTitle" class="peer-badge badge-busy" :title="busyTitle">{{ PEERS_OVERLOADED_BADGE }}</span><span v-if="decor.badge" class="peer-badge" :class="'badge-' + decor.badge.tone">{{ decor.badge.text }}</span> <span v-if="countryCell(peer)" class="peer-country">{{ countryCell(peer) }}</span> <span v-if="olderMark(peer, state)" class="peer-older" :title="olderTitle(peer, state)">{{ PEERS_OLDER }}</span> <span v-if="invitedAs" class="peer-invited-as">{{ invitedAs }}</span>
      <details v-if="hasDetails" class="peer-details"><summary>{{ PEERS_DETAILS }}</summary><span v-if="peer.id" class="peer-code mono">{{ peer.id }}</span> <span v-if="fullId" class="peer-id-full mono">{{ fullId }}</span> <span v-if="versionText(peer)" class="peer-version">{{ versionText(peer) }}</span> <span v-if="trafficText" class="peer-line peer-traffic" :title="PEERS_TRAFFIC_TITLE">{{ trafficText }}</span> <span v-if="trafficText" class="hint peer-traffic-hint">{{ PEERS_TRAFFIC_TITLE }}</span></details></span>
    <span class="peer-meta">{{ meta }}<span v-for="line in decor.lines" :key="line" class="peer-line">{{ line }}</span></span>
    <span class="peer-action">
      <a v-if="action.kind === 'self'" href="#" class="peer-note" @click="onRename">{{ PEERS_EDIT }}</a>
      <span v-else-if="action.kind === 'chosen-ok'" class="peer-chosen">{{ PEERS_CHOSEN_OK }}</span>
      <span v-else-if="action.kind === 'chosen-down'" class="peer-chosen">{{ peersChosenDownText(state.socks?.strict === true) }}</span>
      <button v-else-if="action.kind === 'button'" type="button" class="btn btn-sm" :data-exit-via="peer.id_full" :aria-label="EXIT_VIA_HIM + ': ' + name" @click="emit('exit-via', peer.id_full)">{{ EXIT_VIA_HIM }}</button>
      <span v-else-if="action.kind === 'refused'" class="peer-note">{{ PEERS_REFUSED }}</span>
      <button v-if="decor.mainAction === 'unblock'" type="button" class="btn btn-sm" data-member-action="unblock" :aria-label="unblockAria(name)" @click="emit('member-pick', 'unblock', peer.id_full)">{{ ACTION_UNBLOCK }}</button>
      <MemberMenu v-if="items.length > 0" :id="peer.id_full" :name="name" :items="items" @pick="(key) => emit('member-pick', key, peer.id_full)" />
    </span>
  </li>
</template>
