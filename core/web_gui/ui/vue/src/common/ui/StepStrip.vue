<script setup lang="ts">
// The strip of steps above the wizard screen: passed steps (✓) and steps seen before are buttons, the rest are plain.
import type { StepId, StripStep } from "../../home/wizard/wizard-steps.ts";
import { WIZ_STEP_NAMES, WIZ_STRIP_LABEL } from "../../home/wizard/wizard-texts.ts";

withDefaults(defineProps<{ steps: StripStep[]; hasNet: boolean; idPrefix?: string; id?: string }>(), { idPrefix: "wizard-strip" });
defineEmits<{ go: [id: StepId] }>();
const clickable = (s: StripStep, hasNet: boolean): boolean =>
  s.state === "open" || (s.state === "done" && !(s.id === "join" && hasNet));
</script>

<template>
  <ol :id="id" class="ui-steps" :aria-label="WIZ_STRIP_LABEL">
    <li v-for="(s, i) in steps" :key="s.id" :class="['ui-steps__item', s.state]">
      <button v-if="clickable(s, hasNet)" type="button" :id="`${idPrefix}-${s.id}`" @click="$emit('go', s.id)">
        <span class="ui-steps__dot" aria-hidden="true">{{ s.state === "done" ? "✓" : i + 1 }}</span>
        <span class="ui-steps__name">{{ WIZ_STEP_NAMES[s.id] }}</span>
      </button>
      <span v-else :id="`${idPrefix}-${s.id}`" :aria-current="s.state === 'current' ? 'step' : undefined">
        <span class="ui-steps__dot" aria-hidden="true">{{ s.state === "done" ? "✓" : i + 1 }}</span>
        <span class="ui-steps__name">{{ WIZ_STEP_NAMES[s.id] }}</span>
      </span>
    </li>
  </ol>
</template>
