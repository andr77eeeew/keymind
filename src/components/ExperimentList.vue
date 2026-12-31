<script setup lang="ts">
import { STATUS_TEXT } from "../brain/comparison";
import type { Experiment } from "../typing/api";

/** The experiments behind the brain, or `null` when their file could not be read. */
defineProps<{ experiments: Experiment[] | null }>();
</script>

<template>
  <section class="sec s12">
    <header class="sec__h"><h2>Experiments</h2></header>
    <p v-if="experiments === null" class="sec__note">
      The list of experiments could not be read. The brain works without it.
    </p>
    <template v-else>
      <table class="tbl">
        <thead>
          <tr>
            <th>No.</th>
            <th>Change</th>
            <th>Status</th>
            <th>Result</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="item in experiments" :key="item.id">
            <td class="tnum">{{ item.id }}</td>
            <td>{{ item.change }}</td>
            <td>
              <span
                class="tag"
                :class="{ 'tag--strong': item.status === 'running' }"
                >{{ STATUS_TEXT[item.status] }}</span
              >
            </td>
            <td>{{ item.result }}</td>
          </tr>
        </tbody>
      </table>
      <p class="sec__note sec__note--after">
        Each change to the brain is tested against rules written down before the
        first run.
      </p>
    </template>
  </section>
</template>
