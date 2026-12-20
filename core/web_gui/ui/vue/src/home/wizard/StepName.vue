<script setup lang="ts">
// Wizard name screen (iOS app): the name of this phone, as the other members see it. The wizard saves it on "Finish".
import { inject } from "vue";
import { STORE_KEY } from "../../core/store.ts";
import Field from "../../common/ui/Field.vue";
import Stack from "../../common/ui/Stack.vue";
import { HOME_NAME_LABEL_PHONE, HOME_NAME_PLACEHOLDER } from "../home-card-texts.ts";
import { useHomeContext } from "../use-home.ts";
import { WIZ_NAME_HINT } from "./wizard-texts.ts";

defineEmits<{ enter: [] }>();
const { form, nameView } = useHomeContext(inject(STORE_KEY)!);
const onInput = (): void => { form.name.status = { text: "", cls: "" }; };
</script>

<template>
  <Stack gap="s">
    <Field :label="HOME_NAME_LABEL_PHONE" for-id="wizard-name" :hint="WIZ_NAME_HINT">
      <input type="text" class="input" id="wizard-name" v-model="form.name.draft" :placeholder="HOME_NAME_PLACEHOLDER" :disabled="nameView.readOnly" @focus="form.name.focused = true" @blur="form.name.focused = false" @input="onInput" @keydown.enter.prevent="$emit('enter')">
    </Field>
    <p class="field-status" :class="form.name.status.cls" id="wizard-name-status" role="status" :hidden="!form.name.status.text">{{ form.name.status.text }}</p>
  </Stack>
</template>
