import { defineConfig, devices } from '@playwright/test';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const chromeCandidates = [
	process.env.PLAYWRIGHT_CHROME_PATH,
	join(homedir(), '.local/bin/google-chrome'),
	'/usr/bin/google-chrome',
	'/usr/bin/chromium',
	'/usr/bin/chromium-browser'
].filter((p): p is string => Boolean(p));

const localChrome = chromeCandidates.find((p) => existsSync(p));
const hasStaticBuild =
	!process.env.PLAYWRIGHT_USE_DEV && existsSync(join(process.cwd(), 'build/index.html'));

export default defineConfig({
	testDir: './e2e',
	fullyParallel: true,
	forbidOnly: !!process.env.CI,
	retries: process.env.CI ? 1 : 0,
	workers: process.env.CI ? 2 : undefined,
	reporter: [['list']],
	use: {
		baseURL: 'http://127.0.0.1:4179',
		reducedMotion: 'reduce',
		trace: 'on-first-retry',
		launchOptions: {
			...(localChrome ? { executablePath: localChrome } : {}),
			args: ['--disable-gpu', '--disable-dev-shm-usage']
		}
	},
	projects: [
		{
			name: 'chromium',
			use: { ...devices['Desktop Chrome'] }
		}
	],
	webServer: {
		command: hasStaticBuild
			? 'pnpm preview --host 127.0.0.1 --port 4179 --strictPort'
			: 'pnpm dev --host 127.0.0.1 --port 4179 --strictPort',
		url: 'http://127.0.0.1:4179',
		reuseExistingServer: false,
		timeout: 30_000
	}
});
