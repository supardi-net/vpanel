import {
	controlLiveGitApp,
	createLiveGitApp,
	deleteLiveGitApp,
	deployLiveGitApp,
	fetchLiveGitAppEnv,
	fetchLiveGitAppsState,
	rotateLiveGitAppWebhook,
	rotateLiveGitDeployKey,
	updateLiveGitAppEnv,
	type GitAppRecord,
	type GitAppRuntime,
	type GitAppsState
} from '#lib/api/client';
import { panelStore } from '#lib/stores/panel.svelte';
import { toastStore } from '#lib/stores/toast.svelte';

const MOCK_KEY = 'vpanel_git_apps_mock_v1';

function buildInitialMock(): GitAppsState {
	return {
		apps: [
			{
				id: 'gapp-demo-1',
				slug: 'storefront-next',
				name: 'Storefront Next.js',
				runtime: 'nextjs',
				repoUrl: 'https://github.com/vpanel-demo/storefront-next.git',
				branch: 'main',
				domain: 'store.vpanel.test',
				port: 3100,
				buildCmd: 'npm ci && npm run build',
				startCmd: 'npx next start -H 127.0.0.1 -p $PORT',
				staticDir: '',
				autoSsl: true,
				autoDeploy: true,
				webhookPrefix: 'whg_8a12f0...91cd',
				webhookUrl: '/api/v1/webhooks/git-apps/gapp-demo-1',
				appDir: '/srv/vpanel-sandbox/sites/git-apps/storefront-next',
				systemdUnit: 'vpanel-app-storefront-next.service',
				nginxConfPath: '/etc/nginx/conf.d/vpanel-app-store.vpanel.test.conf',
				status: 'running',
				pid: 1842,
				lastCommitSha: 'a4f921e',
				lastDeployedAt: '2026-12-30 09:10:00 UTC',
				envKeysCount: 4,
				deployments: [
					{
						id: 'dep-1',
						timestamp: '2026-12-30 09:10:00 UTC',
						trigger: 'webhook',
						commitSha: 'a4f921e',
						status: 'ok',
						durationMs: 14200,
						lines: [
							'$ git fetch origin main && git reset --hard origin/main',
							'HEAD is now at a4f921e feat: checkout speed improvement',
							'$ npm ci && npm run build',
							'Route (app) compiled in 6.8s',
							'Wrote hardened systemd unit: vpanel-app-storefront-next.service',
							'Nginx reverse proxy: nginx -t OK & reloaded zero-downtime'
						]
					}
				]
			}
		],
		deployKey: {
			fingerprint: '256 SHA256:vPanelDemoEd25519DeployKeyFingerprint vpanel-git-apps',
			publicKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMockDemoKeyForOfflinePreviewOnly vpanel-git-apps-deploy-key',
			keyPath: '/srv/vpanel-sandbox/plugins/installed/git-apps/data/keys/deploy_ed25519'
		},
		runtimes: { git: true, node: true, npm: true, python3: true, go: true, nginx: true }
	};
}

function loadMock(): GitAppsState {
	if (typeof localStorage === 'undefined') return buildInitialMock();
	try {
		const raw = localStorage.getItem(MOCK_KEY);
		if (raw) return JSON.parse(raw) as GitAppsState;
	} catch {
		// ignore
	}
	return buildInitialMock();
}

class GitAppsStore {
	state = $state<GitAppsState>(loadMock());
	loading = $state(false);
	busyAppId = $state<string | null>(null);
	mockEnvs = $state<Record<string, string>>({
		'gapp-demo-1': 'NODE_ENV=production\nNEXT_PUBLIC_SITE_URL=https://store.vpanel.test\n'
	});

	private persistMock() {
		if (typeof localStorage !== 'undefined') {
			try {
				localStorage.setItem(MOCK_KEY, JSON.stringify(this.state));
			} catch {
				// ignore
			}
		}
	}

	async load() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		this.loading = true;
		const fresh = await fetchLiveGitAppsState(panelStore.liveApiBase, panelStore.liveNodeId());
		this.loading = false;
		if (fresh) this.state = fresh;
	}

	async createApp(payload: {
		name: string;
		runtime: GitAppRuntime;
		repoUrl: string;
		branch: string;
		domain: string;
		port?: number;
		buildCmd?: string;
		startCmd?: string;
		staticDir?: string;
		autoSsl: boolean;
		autoDeploy: boolean;
		envContent: string;
		deployNow: boolean;
	}): Promise<{ ok: boolean; webhookSecret?: string; app?: GitAppRecord }> {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await createLiveGitApp(panelStore.liveApiBase, payload, panelStore.liveNodeId());
			if (!res.ok) {
				toastStore.push('Failed creating Git app', { description: res.message, tone: 'danger' });
				return { ok: false };
			}
			if (res.state) this.state = res.state;
			toastStore.push(`Created ${payload.name}`, {
				description: payload.domain,
				tone: 'ok'
			});
			return { ok: true, webhookSecret: res.webhookSecret, app: res.app };
		}

		const id = `gapp-${Date.now()}`;
		const slug = payload.name.toLowerCase().replace(/[^a-z0-9]+/g, '-');
		const secret = `whg_${Math.random().toString(16).slice(2, 18)}${Math.random().toString(16).slice(2, 18)}`;
		const app: GitAppRecord = {
			id,
			slug,
			name: payload.name,
			runtime: payload.runtime,
			repoUrl: payload.repoUrl,
			branch: payload.branch || 'main',
			domain: payload.domain,
			port: payload.port || 3100 + this.state.apps.length,
			buildCmd: payload.buildCmd ?? 'npm ci && npm run build',
			startCmd: payload.startCmd ?? 'npm start',
			staticDir: payload.staticDir ?? '',
			autoSsl: payload.autoSsl,
			autoDeploy: payload.autoDeploy,
			webhookPrefix: `${secret.slice(0, 10)}...${secret.slice(-4)}`,
			webhookUrl: `/api/v1/webhooks/git-apps/${id}`,
			appDir: `/srv/vpanel-sandbox/sites/git-apps/${slug}`,
			systemdUnit: `vpanel-app-${slug}.service`,
			nginxConfPath: `/etc/nginx/conf.d/vpanel-app-${payload.domain}.conf`,
			status: payload.deployNow ? 'running' : 'pending',
			lastCommitSha: payload.deployNow ? 'c0ffee1' : undefined,
			lastDeployedAt: payload.deployNow ? 'Just now' : undefined,
			envKeysCount: payload.envContent.split('\n').filter((l) => l.includes('=')).length,
			deployments: []
		};
		this.mockEnvs[id] = payload.envContent;
		this.state = { ...this.state, apps: [app, ...this.state.apps] };
		this.persistMock();
		toastStore.push(`Created ${app.name}`, { description: app.domain, tone: 'ok' });
		return { ok: true, webhookSecret: secret, app };
	}

	async deploy(app: GitAppRecord) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyAppId = app.id;
			const res = await deployLiveGitApp(panelStore.liveApiBase, app.id, panelStore.liveNodeId());
			this.busyAppId = null;
			if (res.state) this.state = res.state;
			toastStore.push(res.ok ? `Deployed ${app.name}` : `Deploy failed: ${app.name}`, {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		toastStore.push(`Deployed ${app.name} (mock mode)`, { tone: 'ok' });
	}

	async control(app: GitAppRecord, action: 'start' | 'stop' | 'restart') {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyAppId = app.id;
			const res = await controlLiveGitApp(
				panelStore.liveApiBase,
				app.id,
				action,
				panelStore.liveNodeId()
			);
			this.busyAppId = null;
			if (res.state) this.state = res.state;
			toastStore.push(res.ok ? res.message : `Action failed`, {
				description: res.ok ? undefined : res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		this.state = {
			...this.state,
			apps: this.state.apps.map((a) =>
				a.id === app.id ? { ...a, status: action === 'stop' ? 'stopped' : 'running' } : a
			)
		};
		this.persistMock();
	}

	async remove(app: GitAppRecord) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyAppId = app.id;
			const res = await deleteLiveGitApp(panelStore.liveApiBase, app.id, panelStore.liveNodeId());
			this.busyAppId = null;
			if (res.state) this.state = res.state;
			toastStore.push(res.ok ? res.message : 'Delete failed', {
				tone: res.ok ? 'info' : 'danger'
			});
			return;
		}
		this.state = { ...this.state, apps: this.state.apps.filter((a) => a.id !== app.id) };
		this.persistMock();
		toastStore.push(`Removed ${app.name}`, { tone: 'info' });
	}

	async readEnv(app: GitAppRecord): Promise<string> {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await fetchLiveGitAppEnv(panelStore.liveApiBase, app.id, panelStore.liveNodeId());
			return res?.content ?? '';
		}
		return this.mockEnvs[app.id] ?? '';
	}

	async saveEnv(app: GitAppRecord, content: string): Promise<boolean> {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await updateLiveGitAppEnv(
				panelStore.liveApiBase,
				app.id,
				content,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Failed saving .env', { description: res.message, tone: 'danger' });
				return false;
			}
			if (res.state) this.state = res.state;
			toastStore.push(res.message, { tone: 'ok' });
			return true;
		}
		this.mockEnvs[app.id] = content;
		toastStore.push('Saved .env (chmod 0600)', { tone: 'ok' });
		return true;
	}

	async rotateWebhook(app: GitAppRecord): Promise<string | null> {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await rotateLiveGitAppWebhook(
				panelStore.liveApiBase,
				app.id,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Rotate failed', { description: res.message, tone: 'danger' });
				return null;
			}
			toastStore.push(res.message, { tone: 'ok' });
			await this.load();
			return res.webhookSecret ?? null;
		}
		const sec = `whg_${Math.random().toString(16).slice(2, 26)}`;
		toastStore.push('Rotated HMAC webhook secret', { tone: 'ok' });
		return sec;
	}

	async rotateDeployKey() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await rotateLiveGitDeployKey(panelStore.liveApiBase, panelStore.liveNodeId());
			if (!res.ok) {
				toastStore.push('Key rotation failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.deployKey) {
				this.state = { ...this.state, deployKey: res.deployKey };
			}
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		toastStore.push('Regenerated Ed25519 SSH deploy keypair', { tone: 'ok' });
	}
}

export const gitAppsStore = new GitAppsStore();
