<template>
  <table>
    <tbody>
      <tr v-for="{ id, name, price } in products" :key="id">
        <th scope="row">{{ name }}</th>
        <td :class="[price > 100 && 'is-high', 'n']">
          ${{ price.toFixed(2) }}
        </td>
      </tr>
    </tbody>
  </table>
</template>
