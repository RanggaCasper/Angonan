<script setup lang="ts">
import mark from '../assets/brand/mark.svg'
import wordmark from '../assets/brand/wordmark.png'
</script>

<template>
  <span class="logo" role="img" aria-label="Angonan">
    <img :src="mark" alt="" />
    <!-- The lettering takes the text colour, so it reads on dark and light. -->
    <i :style="{ '--shape': `url(${wordmark})` }" />
  </span>
</template>

<style scoped>
.logo {
  display: inline-flex;
  align-items: flex-end;
  gap: 10px;
}
img {
  height: 24px;
  width: auto;
}
i {
  /* Same proportions as docs/brand/angonan-logo.png. */
  width: 117px;
  aspect-ratio: 1576 / 308;
  /* Baseline of the lettering sits on the foot of the mark. */
  margin-bottom: -6.5px;
  background: currentColor;
  mask: var(--shape) center / contain no-repeat;
}
</style>
