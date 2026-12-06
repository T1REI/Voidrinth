<script setup lang="ts">
import { ref } from 'vue'

import AccountPickerModal from '@/features/minecraft-accounts/account-picker-modal.vue'
import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'

const picker = ref<InstanceType<typeof AccountPickerModal>>()
const minecraftAccounts = injectMinecraftAccounts()

defineExpose({
	show: () => picker.value?.show(),
})
</script>

<template>
	<AccountPickerModal ref="picker" @selected="minecraftAccounts?.refreshValues()" />
</template>
