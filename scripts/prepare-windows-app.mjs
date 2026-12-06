import { constants } from 'node:fs'
import { copyFile } from 'node:fs/promises'

if (process.platform !== 'win32') {
	console.error('Voidrinth 0.1.0 supports Windows only.')
	process.exit(1)
}

const appLib = new URL('../packages/app-lib/', import.meta.url)
try {
	await copyFile(new URL('.env.prod', appLib), new URL('.env', appLib), constants.COPYFILE_EXCL)
} catch (error) {
	if (error.code !== 'EEXIST') throw error
}
