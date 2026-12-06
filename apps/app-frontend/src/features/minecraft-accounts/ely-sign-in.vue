<script setup lang="ts">
import { SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	Input,
	useVIntl,
} from '@modrinth/ui'
import { useMutation } from '@tanstack/vue-query'
import { onBeforeUnmount, ref, useId, watch } from 'vue'

import { signInEly } from '@/platform/app-lib/minecraft-accounts/commands'

const emit = defineEmits<{ selected: []; busy: [value: boolean] }>()
const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const formId = useId()
const form = ref<HTMLFormElement>()
const username = ref('')
const password = ref('')
const otp = ref('')
const needsOtp = ref(false)
const invalid = ref(false)

const messages = defineMessages({
	description: {
		id: 'minecraft-account.ely.description',
		defaultMessage: 'Use your Ely.by skin and play on servers that support Ely.by.',
	},
	code: { id: 'minecraft-account.ely.code', defaultMessage: 'Two-factor code' },
	invalid: {
		id: 'minecraft-account.ely.invalid',
		defaultMessage: 'Check your username, password, and two-factor code.',
	},
})

const signIn = useMutation({
	mutationFn: () =>
		signInEly(username.value, password.value, needsOtp.value ? otp.value : undefined),
	onMutate: () => {
		invalid.value = false
	},
	onSuccess: ({ status }) => {
		if (status === 'signed_in') {
			password.value = ''
			otp.value = ''
			emit('selected')
		} else if (status === 'two_factor_required') {
			needsOtp.value = true
		} else {
			invalid.value = true
		}
	},
	onError: handleError,
})
watch(
	signIn.isPending,
	(pending) => {
		emit('busy', pending)
		if (!pending && signIn.data.value?.status === 'two_factor_required') {
			form.value?.querySelector<HTMLInputElement>('input[autocomplete="one-time-code"]')?.focus()
		}
	},
	{ flush: 'post' },
)
watch(username, () => {
	needsOtp.value = false
	otp.value = ''
	invalid.value = false
})
onBeforeUnmount(() => emit('busy', false))
</script>

<template>
	<form ref="form" class="flex flex-col gap-3" @submit.prevent="signIn.mutate()">
		<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.description) }}</p>
		<label :for="`${formId}-username`" class="text-sm font-semibold">
			{{ formatMessage(commonMessages.emailUsernameLabel) }}
		</label>
		<Input
			:id="`${formId}-username`"
			v-model="username"
			autocomplete="username"
			required
			:disabled="signIn.isPending.value"
		/>
		<label :for="`${formId}-password`" class="text-sm font-semibold">
			{{ formatMessage(commonMessages.passwordLabel) }}
		</label>
		<Input
			:id="`${formId}-password`"
			v-model="password"
			type="password"
			autocomplete="current-password"
			required
			:disabled="signIn.isPending.value"
		/>
		<template v-if="needsOtp">
			<label :for="`${formId}-otp`" class="text-sm font-semibold">
				{{ formatMessage(messages.code) }}
			</label>
			<Input
				:id="`${formId}-otp`"
				v-model="otp"
				autocomplete="one-time-code"
				inputmode="numeric"
				pattern="[0-9]{6}"
				required
				:disabled="signIn.isPending.value"
			/>
		</template>
		<p v-if="invalid" class="m-0 text-sm text-red" role="alert">
			{{ formatMessage(messages.invalid) }}
		</p>
		<Button native-type="submit" :disabled="signIn.isPending.value">
			<SpinnerIcon v-if="signIn.isPending.value" class="animate-spin" />
			{{ formatMessage(commonMessages.signInButton) }}
		</Button>
	</form>
</template>
