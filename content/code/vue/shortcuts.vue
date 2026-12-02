<template>
  <div
    tabindex="0"
    @keydown.ctrl.enter.prevent="send"
    @keydown.esc="$emit('close')"
    @keydown.up.exact="move(-1)"
    @keydown.down.exact="move(+1)"
  >
    <slot name="item" v-bind="{ index, total: items.length }" />
    <small>{{ index + 1 }}/{{ items.length }}</small>
  </div>
</template>
