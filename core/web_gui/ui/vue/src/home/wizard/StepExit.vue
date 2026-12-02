<script setup lang="ts">
// Wizard exit screen: the member to route sites through, and (in a browser) this computer's own switch.
// A town with no other member has nobody to choose: the screen asks to invite the first member instead.
import { computed, inject } from "vue";
import { STORE_KEY } from "../../core/store.ts";
import ExitCard from "../ExitCard.vue";
import InviteFirst from "./InviteFirst.vue";
import ThisComputerCard from "../ThisComputerCard.vue";
import { useHomeContext } from "../use-home.ts";
import { isAlone } from "./alone.ts";
import { WIZ_EXIT_ALONE_HINT, WIZ_EXIT_ALONE_TITLE, WIZ_EXIT_COMPUTER_TITLE, WIZ_EXIT_DIRECT_WARN, WIZ_SKIP } from "./wizard-texts.ts";

defineProps<{ inApp: boolean }>();
defineEmits<{ skip: [] }>();
const store = inject(STORE_KEY)!;
const { form } = useHomeContext(store);
const alone = computed(() => isAlone(store.state));
</script>

<template>
  <div v-if="alone" id="wizard-exit-alone" class="wizard-exit-alone">
    <h3 id="wizard-q" class="wizard-q" tabindex="-1">{{ WIZ_EXIT_ALONE_TITLE }}</h3>
    <InviteFirst />
    <p class="hint" id="wizard-exit-alone-hint">{{ WIZ_EXIT_ALONE_HINT }}</p>
    <button type="button" class="link-more" id="wizard-exit-skip" @click="$emit('skip')">{{ WIZ_SKIP }}</button>
  </div>
  <template v-else>
    <ExitCard bare />
    <p v-if="form.exitChoice === ''" class="hint" id="exit-direct-warn">{{ WIZ_EXIT_DIRECT_WARN }}</p>
    <template v-if="!inApp">
      <h4>{{ WIZ_EXIT_COMPUTER_TITLE }}</h4>
      <ThisComputerCard bare />
    </template>
  </template>
</template>
