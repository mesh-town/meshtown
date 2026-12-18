<script setup lang="ts">
// "Exit via…" (like the tray submenu): a single choice of exit (`v-model` on `form.exitChoice`, not `:checked`
// from the store: on a PUT refusal the value returns, and Vue redraws the radio button) and "Check site".
// `bare` — without the card, the header and the site check (setup step 3); the `#exit-explain` paragraph about "exit"
// is always visible: it is the only place where the word is explained.
import { computed, inject } from "vue";
import { exitViaText } from "../../common/words.ts";
import { STORE_KEY } from "../../core/store.ts";
import { countryName, countryTag, exitMetaText, exitBusyMark, exitValue, notOffered } from "./exit-list.ts";
import {
  HOME_EXIT_DIRECT, HOME_EXIT_EXPLAIN, HOME_EXIT_LIST_HINT, HOME_EXIT_LIST_CHANGE, HOME_EXIT_LIST_HINT_STRICT, HOME_EXIT_NONE, HOME_EXIT_SEARCHING, HOME_EXIT_TITLE, HOME_FIND_ARIA, HOME_FIND_BTN, HOME_FIND_LEAD,
  HOME_FIND_NO_NET, HOME_FIND_PLACEHOLDER, findCheckingText, findEmptyText, findOkText,
} from "../home-card-texts.ts";
import { NETS_EXIT_ALL, NETS_EXIT_NONE_IN, netsExitNoNetText, netsExitNotOfferedText } from "../nets-texts.ts";
import { inTvPage } from "../browser/browser-setup.ts";
import { onTvTileKey } from "../tv-keys.ts";
import { useHomeContext } from "../use-home.ts";
import { WIZ_EXIT_LIST_HINT } from "../wizard/wizard-texts.ts";
import Card from "../../common/ui/Card.vue";
import Stack from "../../common/ui/Stack.vue";

defineProps<{ bare?: boolean }>();
const tv = inTvPage();
const tileTab = tv ? 0 : undefined;
const radioTab = tv ? -1 : undefined;
const store = inject(STORE_KEY)!;
const strict = computed(() => store.state?.socks?.strict === true);
const { form, candidates, exitGroups, multi, findView, hasNet, searching, warning, noProxyNet, ...h } = useHomeContext(store);
</script>

<template>
  <Card :bare="bare" id="home-exit" title-id="home-exit-title">
    <template #title>{{ HOME_EXIT_TITLE }} <span v-if="multi" class="hint exit-all-nets">{{ NETS_EXIT_ALL }}</span></template>
    <Stack gap="m">
    <p class="hint" id="exit-explain">{{ HOME_EXIT_EXPLAIN }}</p>
    <p v-if="warning" id="exit-warning" class="alert">{{ warning.hint }}</p>
    <div id="exit-list">
      <div class="exit-tiles exit-tiles-direct"><label class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input type="radio" name="exit-choice" id="exit-direct" :tabindex="radioTab" value="" v-model="form.exitChoice" @change="h.chooseDirect"><span class="exit-label-text">{{ HOME_EXIT_DIRECT }}</span></label></div>
      <template v-for="g in exitGroups" :key="g.slot">
        <h3 v-if="multi" class="exit-group-title" :data-slot="g.slot">{{ g.title }}</h3>
        <div v-if="g.items.length" class="exit-tiles" :data-slot="g.slot">
        <label v-for="c in g.items" :key="c.idFull" class="exit-row exit-tile" :tabindex="tileTab" @keydown="onTvTileKey"><input :tabindex="radioTab" type="radio" name="exit-choice" class="exit-choice" :data-id="c.idFull" :data-slot="g.slot" :value="exitValue(g.slot, c.idFull, multi)" :disabled="c.blocked" v-model="form.exitChoice" @change="h.chooseExit(exitValue(g.slot, c.idFull, multi))"><span class="exit-label-text" :data-id="c.idFull" :title="c.country ? countryName(c.country) : undefined">{{ c.label }}{{ countryTag(c) }}</span><span class="exit-meta" :data-id="c.idFull">{{ exitMetaText(c) }}<span v-if="exitBusyMark(c)" class="exit-busy">{{ exitBusyMark(c) }}</span></span></label>
        </div>
        <template v-for="c in g.items" :key="c.idFull">
        <p v-if="notOffered(c)" class="hint alert exit-not-offered" :data-slot="g.slot">{{ netsExitNotOfferedText(c.label, strict) }}</p>
        </template>
        <p v-if="multi && !g.items.length" class="hint exit-group-none" :data-slot="g.slot">{{ NETS_EXIT_NONE_IN }}</p>
      </template>
      <p v-if="!candidates.length && searching" class="hint" id="exit-searching"><span class="spinner" aria-hidden="true"></span> {{ HOME_EXIT_SEARCHING }}</p>
      <p v-else-if="!candidates.length && !multi" class="hint">{{ HOME_EXIT_NONE }}</p>
      <p v-if="noProxyNet" class="hint alert" id="exit-no-net">{{ netsExitNoNetText(strict) }}</p>
    </div>
    <p v-if="!multi" class="hint" id="exit-list-hint" :hidden="!candidates.length">{{ strict ? HOME_EXIT_LIST_HINT_STRICT : bare ? WIZ_EXIT_LIST_HINT : HOME_EXIT_LIST_HINT }}<template v-if="!bare">{{ " " }}<a href="#settings" class="link-more" id="exit-list-change">{{ HOME_EXIT_LIST_CHANGE }}</a></template></p>
    <p class="field-status" :class="form.exitStatus.cls" id="exit-list-status" role="status" :hidden="!form.exitStatus.text">{{ form.exitStatus.text }}</p>
    <template v-if="!bare">
      <div v-if="hasNet" class="hero-row">
        <span class="field-label-inline">{{ HOME_FIND_LEAD }}</span>
        <input type="text" class="input" id="find-exit-input" v-model="form.findDraft" :placeholder="HOME_FIND_PLACEHOLDER" :aria-label="HOME_FIND_ARIA">
        <button type="button" class="btn" id="find-exit-btn" @click="h.findExit">{{ HOME_FIND_BTN }}</button>
      </div>
      <p v-else class="hint" id="find-exit-no-network">{{ HOME_FIND_NO_NET }}</p>
      <p class="hint" id="find-exit-result" :hidden="findView.kind === 'none' && !form.findError">
        <template v-if="form.findError">{{ form.findError }}</template>
        <template v-else-if="findView.kind === 'checking'">{{ findCheckingText(findView.domain) }}</template>
        <template v-else-if="findView.kind === 'empty'">{{ findEmptyText(findView.domain) }}</template>
        <template v-else-if="findView.kind === 'ok'"><span class="find-exit-domain">{{ findOkText(findView.domain) }}</span> <button v-for="item in findView.items" :key="item.idFull" type="button" class="btn btn-sm" :data-exit-via="item.idFull" @click="h.chooseExit(h.viaValue(item.idFull))">{{ exitViaText(item.label) }}</button></template>
      </p>
    </template>
    </Stack>
  </Card>
</template>
