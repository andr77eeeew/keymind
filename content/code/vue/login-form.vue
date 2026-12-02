<template>
  <form @submit.prevent="login({ email, password })">
    <label for="email">Email</label>
    <input id="email" v-model.trim="email" type="email" required />
    <label for="password">Password</label>
    <input id="password" v-model="password" type="password" />
    <p v-if="error" role="alert">{{ error.message }}</p>
    <button :disabled="!email || password.length < 8">Log in</button>
  </form>
</template>
