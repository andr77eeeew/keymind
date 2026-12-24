<script setup lang="ts">
import type { Span } from "../typing/opening";

defineProps<{ spans: readonly Span[] }>();
</script>

<template>
  <template v-for="(span, index) in spans" :key="index"
    ><mark v-if="span.as === 'mark'" class="mark" data-tone="teal">{{
      span.text
    }}</mark
    ><b v-else-if="span.as === 'gram'" class="gram">{{ span.text }}</b
    ><span v-else-if="span.as === 'code'" class="code-char">{{
      span.text
    }}</span
    ><template v-else>{{ span.text }}</template></template
  >
</template>
