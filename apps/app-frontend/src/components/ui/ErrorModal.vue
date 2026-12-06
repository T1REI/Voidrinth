<script setup>
import {
	CheckIcon,
	DropdownIcon,
	FolderOpenIcon,
	HammerIcon,
	LogInIcon,
	TextSearchIcon,
	UpdatedIcon,
	WrenchIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	ButtonLink,
	Collapsible,
	defineMessages,
	injectNotificationManager,
	IntlFormatted,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import { ChatIcon } from '@/assets/icons'
import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { handleSevereError } from '@/composables/use-error.js'
import { login as login_flow, set_default_user } from '@/helpers/auth.js'
import { install_existing_instance } from '@/helpers/install'
import { cancel_directory_change } from '@/helpers/settings.ts'
import { showAppDbBackupsFolder } from '@/helpers/utils.js'
import { openExternalUrl } from '@/platform/external-links'
import { useCopyAsPaste } from '@/shared/composables/use-copy-as-paste'

const { handleError } = injectNotificationManager()
const copyAsPaste = useCopyAsPaste()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	inspectDebugInfo: {
		id: 'app.error.inspect-debug-info',
		defaultMessage: 'Inspect debug info',
	},
	copiedDebugInfo: {
		id: 'app.error.copied-debug-info',
		defaultMessage: 'Copied',
	},
	openBackupsFolder: {
		id: 'app.error.state-init.open-backups-folder',
		defaultMessage: 'Open backups folder',
	},
})

const errorModal = ref()
const error = ref()
const closable = ref(true)
const errorCollapsed = ref(false)

const errorType = ref('unknown')
const titleByError = {
	unknown: 'unknownTitle',
	minecraft_auth: 'authTitle',
	directory_move: 'moveTitle',
	no_loader_version: 'loaderTitle',
	state_init: 'startupTitle',
}
const supportLink = ref('https://support.modrinth.com')
const metadata = ref({})

defineExpose({
	async show(errorVal, context, canClose = true, source = null) {
		console.log(errorVal, context, canClose, source)
		closable.value = canClose

		if (errorVal.code?.startsWith('minecraft_auth_')) {
			errorType.value = 'minecraft_auth'
			supportLink.value =
				'https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues'

			if (errorVal.code === 'minecraft_auth_network') {
				metadata.value.network = true
			}
			if (errorVal.code === 'minecraft_auth_connection_refused') {
				metadata.value.hostsFile = true
			}
		} else if (errorVal.code?.startsWith('directory_move_')) {
			errorType.value = 'directory_move'
			supportLink.value = 'https://support.modrinth.com'

			if (errorVal.code === 'directory_move_permission_denied') {
				metadata.value.readOnly = true
			}

			if (errorVal.code === 'directory_move_no_space') {
				metadata.value.notEnoughSpace = true
			}
		} else if (errorVal.code === 'no_loader_version') {
			errorType.value = 'no_loader_version'
			supportLink.value = 'https://support.modrinth.com'
			metadata.value.instanceId = context.instanceId
		} else if (source === 'state_init') {
			errorType.value = 'state_init'
			supportLink.value = 'https://support.modrinth.com'
		} else {
			errorType.value = 'unknown'
			supportLink.value = 'https://support.modrinth.com'
			metadata.value = {}
		}

		error.value = errorVal
		errorModal.value.show()
	},
})

const loadingMinecraft = ref(false)
async function loginMinecraft() {
	try {
		loadingMinecraft.value = true
		const loggedIn = await login_flow()

		if (loggedIn) {
			await set_default_user(loggedIn.profile.id).catch(handleError)
		}

		loadingMinecraft.value = false
		errorModal.value.hide()
	} catch (err) {
		loadingMinecraft.value = false
		handleSevereError(err)
	}
}

async function cancelDirectoryChange() {
	try {
		await cancel_directory_change()
		window.location.reload()
	} catch (err) {
		handleError(err)
	}
}

function retryDirectoryChange() {
	window.location.reload()
}

async function openDbBackupsFolder() {
	await showAppDbBackupsFolder().catch(handleError)
}

const loadingRepair = ref(false)
async function repairInstance() {
	loadingRepair.value = true
	try {
		await install_existing_instance(metadata.value.instanceId, false)
		errorModal.value.hide()
	} catch (err) {
		handleSevereError(err)
	}
	loadingRepair.value = false
}

const hasDebugInfo = computed(
	() =>
		errorType.value === 'directory_move' ||
		errorType.value === 'minecraft_auth' ||
		errorType.value === 'state_init' ||
		errorType.value === 'no_loader_version',
)

const debugInfo = computed(() => error.value.message ?? error.value ?? 'No error message.')

const copied = ref(false)
const copying = ref(false)

async function inspectDebugInfo(text) {
	copying.value = true
	try {
		const url = await copyAsPaste(text)
		if (url) await openExternalUrl(url)
	} finally {
		copying.value = false
	}
	copied.value = true
	setTimeout(() => {
		copied.value = false
	}, 3000)
}

const localized = defineMessages({
	networkTitle: { id: 'app.error.details.network-title', defaultMessage: 'Network issues' },
	otherAccount: {
		id: 'app.error.details.other-account',
		defaultMessage: 'Try another Microsoft account',
	},
	otherAccountHelp: {
		id: 'app.error.details.other-account-help',
		defaultMessage:
			"Double check you've signed in with the right account. You may own Minecraft on a different Microsoft account.",
	},
	tryOtherAccount: {
		id: 'app.error.details.try-other-account',
		defaultMessage: 'Try another account',
	},
	gamePass: {
		id: 'app.error.details.game-pass',
		defaultMessage: 'Using PC Game Pass, coming from Bedrock, or just bought the game?',
	},
	retrySignIn: { id: 'app.error.details.retry-sign-in', defaultMessage: 'Try signing in again' },
	directoryPermissions: {
		id: 'app.error.details.directory-permissions',
		defaultMessage: 'Change directory permissions',
	},
	directoryPermissionsHelp: {
		id: 'app.error.details.directory-permissions-help',
		defaultMessage:
			'Voidrinth cannot write to the selected folder. Change its permissions and try again, or cancel the move.',
	},
	diskSpace: { id: 'app.error.details.disk-space', defaultMessage: 'Not enough space' },
	diskSpaceHelp: {
		id: 'app.error.details.disk-space-help',
		defaultMessage:
			'There is not enough space on the selected drive. Free some space and try again, or cancel the move.',
	},
	directoryMoveHelp: {
		id: 'app.error.details.directory-move-help',
		defaultMessage:
			'Voidrinth could not move to the selected folder. Contact support or cancel the move.',
	},
	directoryRetry: {
		id: 'app.error.details.directory-retry',
		defaultMessage: 'Retry directory change',
	},
	directoryCancel: {
		id: 'app.error.details.directory-cancel',
		defaultMessage: 'Cancel directory change',
	},
	loadingHelp: {
		id: 'app.error.details.loading-help',
		defaultMessage: 'Voidrinth could not start. One or more app files may be missing or damaged.',
	},
	tryFollowing: { id: 'app.error.details.try-following', defaultMessage: 'Try the following:' },
	checkConnection: {
		id: 'app.error.details.check-connection',
		defaultMessage: 'Check your internet connection, then restart the app.',
	},
	redownload: { id: 'app.error.details.redownload', defaultMessage: 'Download the app again.' },
	missingLoader: {
		id: 'app.error.details.missing-loader',
		defaultMessage: 'Voidrinth could not find the loader version for this instance.',
	},
	repairHelp: {
		id: 'app.error.details.repair-help',
		defaultMessage: 'Repair the instance using the button below.',
	},
	repair: { id: 'app.error.details.repair', defaultMessage: 'Repair instance' },
	getSupport: { id: 'app.error.details.get-support', defaultMessage: 'Get support' },
	close: { id: 'app.error.details.close', defaultMessage: 'Close' },
	debugInfo: { id: 'app.error.details.debug-info', defaultMessage: 'Debug information' },
	unknownTitle: { id: 'app.error.details.unknown-title', defaultMessage: 'An error occurred' },
	authTitle: {
		id: 'app.error.details.auth-title',
		defaultMessage: 'Unable to sign in to Minecraft',
	},
	moveTitle: {
		id: 'app.error.details.move-title',
		defaultMessage: 'Could not change app directory',
	},
	loaderTitle: { id: 'app.error.details.loader-title', defaultMessage: 'No loader selected' },
	startupTitle: {
		id: 'app.error.details.startup-title',
		defaultMessage: 'Error initializing Voidrinth',
	},
	connectionHelp: {
		id: 'app.error.details.connection-help',
		defaultMessage:
			'Voidrinth could not connect to Microsoft. Check your connection and try again. If the issue persists, follow the steps in the <link>support article</link>.',
	},
	connectionRefused: {
		id: 'app.error.details.connection-refused',
		defaultMessage:
			'A Microsoft, Xbox, or Minecraft server refused the connection. The hosts file may be blocking it. See the <link>support article</link> for help.',
	},
	officialLauncher: {
		id: 'app.error.details.official-launcher',
		defaultMessage:
			'Sign in with the <link>official Minecraft Launcher</link> first, then try signing in here.',
	},
	supportHelp: {
		id: 'app.error.details.support-help',
		defaultMessage:
			'If the problem persists, open our <link>support page</link> and start a chat. Include the diagnostic information below.',
	},
})
</script>

<template>
	<ModalWrapper
		ref="errorModal"
		:header="formatMessage(localized[titleByError[errorType]])"
		:closable="closable"
	>
		<div class="modal-body max-w-[550px]">
			<div class="markdown-body">
				<template v-if="errorType === 'minecraft_auth'">
					<template v-if="metadata.network">
						<h3>{{ formatMessage(localized.networkTitle) }}</h3>
						<p>
							<IntlFormatted :message-id="localized.connectionHelp"
								><template #link="{ children }"
									><a
										href="https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues#h_e71a5f805f"
										><component :is="() => children" /></a></template
							></IntlFormatted>
						</p>
					</template>
					<template v-else-if="metadata.hostsFile">
						<h3>{{ formatMessage(localized.networkTitle) }}</h3>
						<p>
							<IntlFormatted :message-id="localized.connectionRefused"
								><template #link="{ children }"
									><a
										href="https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues#h_d694a29256"
										><component :is="() => children" /></a></template
							></IntlFormatted>
						</p>
					</template>
					<template v-else>
						<h3>{{ formatMessage(localized.otherAccount) }}</h3>
						<p>
							{{ formatMessage(localized.otherAccountHelp) }}
						</p>
						<div class="cta-button">
							<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
								<LogInIcon /> {{ formatMessage(localized.tryOtherAccount) }}
							</button>
						</div>
						<h3>{{ formatMessage(localized.gamePass) }}</h3>
						<p>
							<IntlFormatted :message-id="localized.officialLauncher"
								><template #link="{ children }"
									><a href="https://www.minecraft.net/en-us/download"
										><component :is="() => children" /></a></template
							></IntlFormatted>
						</p>
					</template>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
							<LogInIcon /> {{ formatMessage(localized.retrySignIn) }}
						</button>
					</div>
				</template>
				<template v-if="errorType === 'directory_move'">
					<template v-if="metadata.readOnly">
						<h3>{{ formatMessage(localized.directoryPermissions) }}</h3>
						<p>
							{{ formatMessage(localized.directoryPermissionsHelp) }}
						</p>
					</template>
					<template v-else-if="metadata.notEnoughSpace">
						<h3>{{ formatMessage(localized.diskSpace) }}</h3>
						<p>
							{{ formatMessage(localized.diskSpaceHelp) }}
						</p>
					</template>
					<template v-else>
						<p>
							{{ formatMessage(localized.directoryMoveHelp) }}
						</p>
					</template>

					<div class="cta-button">
						<button class="btn" @click="retryDirectoryChange">
							<UpdatedIcon /> {{ formatMessage(localized.directoryRetry) }}
						</button>
						<button class="btn btn-danger" @click="cancelDirectoryChange">
							<XIcon /> {{ formatMessage(localized.directoryCancel) }}
						</button>
					</div>
				</template>
				<template v-else-if="errorType === 'state_init'">
					<p>
						{{ formatMessage(localized.loadingHelp) }}
					</p>
					<p>{{ formatMessage(localized.tryFollowing) }}</p>
					<ul>
						<li>{{ formatMessage(localized.checkConnection) }}</li>
						<li>{{ formatMessage(localized.redownload) }}</li>
					</ul>
				</template>
				<template v-else-if="errorType === 'no_loader_version'">
					<p>{{ formatMessage(localized.missingLoader) }}</p>
					<p>{{ formatMessage(localized.repairHelp) }}</p>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingRepair" @click="repairInstance">
							<HammerIcon /> {{ formatMessage(localized.repair) }}
						</button>
					</div>
				</template>
				<template v-else>
					{{ debugInfo }}
				</template>
				<template v-if="hasDebugInfo">
					<div class="w-full h-[1px] bg-surface-5 mb-3"></div>
					<p>
						<IntlFormatted :message-id="localized.supportHelp"
							><template #link="{ children }"
								><a :href="supportLink"><component :is="() => children" /></a></template
						></IntlFormatted>
					</p>
				</template>
			</div>
			<div class="flex items-center gap-2">
				<ButtonLink :href="supportLink" @click="errorModal.hide()"
					><ChatIcon /> {{ formatMessage(localized.getSupport) }}</ButtonLink
				>
				<Button v-if="closable" @click="errorModal.hide()"
					><XIcon /> {{ formatMessage(localized.close) }}</Button
				>
			</div>
			<template v-if="hasDebugInfo">
				<div class="flex flex-col gap-2">
					<div class="w-full h-[1px] bg-surface-5"></div>

					<div class="overflow-clip">
						<button
							class="flex items-center justify-between w-full bg-transparent border-0 py-4 cursor-pointer"
							@click="errorCollapsed = !errorCollapsed"
						>
							<span class="flex items-center gap-2 text-contrast font-extrabold m-0">
								<WrenchIcon class="h-4 w-4" />
								{{ formatMessage(localized.debugInfo) }}
							</span>
							<DropdownIcon
								class="h-5 w-5 text-secondary transition-transform"
								:class="{ 'rotate-180': !errorCollapsed }"
							/>
						</button>
						<Collapsible :collapsed="errorCollapsed">
							<div class="p-3 bg-surface-2 rounded-2xl text-xs flex flex-col gap-3 max-w-full">
								<div
									class="m-0 p-0 rounded-none bg-transparent text-sm font-mono break-words overflow-auto"
								>
									{{ debugInfo }}
									<button class="btn" @click="openDbBackupsFolder">
										<FolderOpenIcon aria-hidden="true" />
										{{ formatMessage(messages.openBackupsFolder) }}
									</button>
								</div>
								<Button
									type="outlined"
									size="xs"
									class="w-fit"
									:disabled="copied || copying"
									@click="inspectDebugInfo(debugInfo)"
								>
									<CheckIcon v-if="copied" />
									<TextSearchIcon v-else />
									{{ formatMessage(copied ? messages.copiedDebugInfo : messages.inspectDebugInfo) }}
								</Button>
							</div>
						</Collapsible>
					</div>
				</div>
			</template>
		</div>
	</ModalWrapper>
</template>

<style>
.light-mode {
	--color-orange-bg: rgba(255, 163, 71, 0.2);
}

.dark-mode,
.oled-mode,
.void-mode {
	--color-orange-bg: rgba(224, 131, 37, 0.2);
}
</style>

<style scoped lang="scss">
.cta-button {
	display: flex;
	align-items: center;
	justify-content: center;
	padding: 0.5rem;
	gap: 0.5rem;
}

.warning-banner {
	display: flex;
	flex-direction: column;
	gap: 0.5rem;
	padding: var(--gap-lg);
	background-color: var(--color-orange-bg);
	border: 2px solid var(--color-orange);
	border-radius: var(--radius-md);
	margin-bottom: 1rem;
}

.warning-banner__title {
	display: flex;
	align-items: center;
	gap: 0.5rem;
	font-weight: 700;

	svg {
		color: var(--color-orange);
		height: 1.5rem;
		width: 1.5rem;
	}
}

.modal-body {
	display: flex;
	flex-direction: column;
	gap: var(--gap-md);
}

.markdown-body {
	overflow: auto;
}
</style>
