<script setup lang="ts">
// The one question on the Overview card: the same tiles as in the setup wizard, with the "Details" line under them.
import { computed } from "vue";
import ChoiceGroup from "../common/ui/ChoiceGroup.vue";
import WhatDetails from "./wizard/WhatDetails.vue";
import { WHAT_QUESTION } from "./wizard/mode-texts.ts";
import { whatOptions } from "./wizard/what-options.ts";
import type { WhatId } from "./wizard/wizard-steps.ts";
import Stack from "../common/ui/Stack.vue";

const props = defineProps<{ offered: boolean; picked: WhatId | null; running?: boolean }>();
const emit = defineEmits<{ pick: [id: WhatId] }>();
const options = computed(() => whatOptions(props.offered, props.running));
</script>

<template>
  <Stack gap="s">
  <span class="ui-label" id="scope-q">{{ WHAT_QUESTION }}</span>
  <ChoiceGroup group-id="scope-seg" label-id="scope-q" :options="options" :picked="picked" @pick="(x) => emit('pick', x as WhatId)" />
  <WhatDetails v-if="picked" :what="picked" />
  </Stack>
</template>
