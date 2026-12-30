<script lang="ts">
	import type { GitAppRecord, GitAppRuntime } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { gitAppsStore } from '#lib/stores/gitApps.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Copy,
		ExternalLink,
		FileCode2,
		GitBranch,
		KeyRound,
		Play,
		Plus,
		RefreshCw,
		Rocket,
		RotateCw,
		Save,
		ScrollText,
		Square,
		Trash2,
		Webhook
	} from '@lucide/svelte';

	const RUNTIME_PRESETS: Record<
		GitAppRuntime,
		{ label: string; buildCmd: string; startCmd: string; staticDir: string }
	> = {
		nodejs: { label: 'Node.js / Express', buildCmd: 'npm ci && npm run build', startCmd: 'npm start', staticDir: '' },
		nextjs: { label: 'Next.js (SSR)', buildCmd: 'npm ci && npm run build', startCmd: 'npx next start -H 127.0.0.1 -p $PORT', staticDir: '' },
		sveltekit: { label: 'SvelteKit (adapter-node)', buildCmd: 'npm ci && npm run build', startCmd: 'HOST=127.0.0.1 node build/index.js', staticDir: '' },
		python: {
			label: 'Python (FastAPI / Uvicorn)',
			buildCmd: 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt',
			startCmd: '.venv/bin/uvicorn main:app --host 127.0.0.1 --port $PORT',
			staticDir: ''
		},
		go: { label: 'Go Binary', buildCmd: 'go build -o ./app .', startCmd: './app', staticDir: '' },
		static: { label: 'Static SPA (Vite / React / Vue)', buildCmd: 'npm ci && npm run build', startCmd: '', staticDir: 'dist' }
	};

	let addOpen = $state(false);
	let creating = $state(false);
	let appName = $state('');
	let appRuntime = $state<GitAppRuntime>('nodejs');
	let appRepo = $state('');
	let appBranch = $state('main');
	let appDomain = $state('');
	let appPort = $state(3100);
	let appBuildCmd = $state(RUNTIME_PRESETS.nodejs.buildCmd);
	let appStartCmd = $state(RUNTIME_PRESETS.nodejs.startCmd);
	let appStaticDir = $state('');
	let appAutoSsl = $state(true);
	let appAutoDeploy = $state(true);
	let appDeployNow = $state(true);
	let appEnvInitial = $state('NODE_ENV=production\n');

	// Modals: .env editor, build logs, HMAC webhook secret
	let envApp = $state<GitAppRecord | null>(null);
	let envBuffer = $state('');
	let savingEnv = $state(false);
	let logsApp = $state<GitAppRecord | null>(null);
	let webhookApp = $state<GitAppRecord | null>(null);
	let revealedSecret = $state<string | null>(null);

	function onRuntimeChange() {
		const preset = RUNTIME_PRESETS[appRuntime];
		appBuildCmd = preset.buildCmd;
		appStartCmd = preset.startCmd;
		appStaticDir = preset.staticDir;
	}

	async function handleCreateApp(e: SubmitEvent) {
		e.preventDefault();
		if (!appName.trim() || !appRepo.trim() || !appDomain.trim()) return;
		creating = true;
		const res = await gitAppsStore.createApp({
			name: appName.trim(),
			runtime: appRuntime,
			repoUrl: appRepo.trim(),
			branch: appBranch.trim() || 'main',
			domain: appDomain.trim(),
			port: Number(appPort) || undefined,
			buildCmd: appBuildCmd,
			startCmd: appStartCmd,
			staticDir: appStaticDir,
			autoSsl: appAutoSsl,
			autoDeploy: appAutoDeploy,
			envContent: appEnvInitial,
			deployNow: appDeployNow
		});
		creating = false;
		if (res.ok) {
			addOpen = false;
			appName = '';
			appRepo = '';
			appDomain = '';
			if (res.app && res.webhookSecret) {
				webhookApp = res.app;
				revealedSecret = res.webhookSecret;
			}
		}
	}

	async function openEnvEditor(app: GitAppRecord) {
		envApp = app;
		envBuffer = await gitAppsStore.readEnv(app);
	}

	async function handleSaveEnv() {
		if (!envApp) return;
		savingEnv = true;
		const ok = await gitAppsStore.saveEnv(envApp, envBuffer);
		savingEnv = false;
		if (ok) envApp = null;
	}

	async function handleDelete(app: GitAppRecord) {
		const ok = await confirmStore.ask({
			title: 'Delete Git Application?',
			description: 'Stops the app runtime and removes its systemd unit and Nginx reverse proxy vhost.',
			target: `${app.name} (${app.domain})`,
			confirmLabel: 'Hold to Delete App',
			mode: 'hold'
		});
		if (ok) await gitAppsStore.remove(app);
	}

	async function copyText(text: string, label: string) {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// ignore headless
		}
		toastStore.push(`${label} copied`, { tone: 'ok' });
	}

	function fullWebhookUrl(app: GitAppRecord): string {
		const origin = typeof window !== 'undefined' ? window.location.origin : 'https://panel.example.com';
		return `${origin}${app.webhookUrl}`;
	}
</script>

<div class="space-y-5">
	<!-- Header -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Git Deploy &amp; App Manager</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Deploy Node.js, Next.js, SvelteKit, Python, Go, or Static apps directly from GitHub/GitLab with zero Dockerfiles — auto-wired to systemd, Nginx TLS 1.3, and HMAC push webhooks.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 shrink-0">
			<a href="/plugins/git-apps/keys" class="vp-btn vp-btn-secondary text-xs">
				<KeyRound size={13} />
				SSH Deploy Key
			</a>
			<button type="button" class="vp-btn vp-btn-primary text-xs" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Deploy Git App
			</button>
		</div>
	</div>

	<!-- Host Runtime Availability Strip -->
	<div class="flex flex-wrap items-center gap-2 text-xs">
		<span class="text-[11px] font-medium" style="color: var(--text-muted);">Detected Host Runtimes:</span>
		{#each Object.entries(gitAppsStore.state.runtimes) as [rt, ok] (rt)}
			<Badge tone={ok ? 'ok' : 'neutral'} dot>{rt}</Badge>
		{/each}
	</div>

	<!-- Applications List -->
	{#if gitAppsStore.state.apps.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
			<GitBranch size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No Git applications deployed yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Connect any public or private GitHub/GitLab repository to automate build, `.env` secrets, systemd supervision, Nginx SSL proxy, and push-to-deploy webhooks.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4 text-xs" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Deploy First App
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each gitAppsStore.state.apps as app (app.id)}
				<article class="vp-card p-4 space-y-3">
					<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-center">
						<div class="min-w-0 space-y-1">
							<div class="flex flex-wrap items-center gap-2">
								<h4 class="text-sm font-semibold truncate">{app.name}</h4>
								<Badge tone="accent">{RUNTIME_PRESETS[app.runtime]?.label ?? app.runtime}</Badge>
								{#if app.status === 'running'}
									<Badge tone="ok" dot>Running{app.runtime !== 'static' ? ` :${app.port}` : ''}</Badge>
								{:else if app.status === 'building'}
									<Badge tone="warn" dot>Building…</Badge>
								{:else if app.status === 'failed'}
									<Badge tone="danger" dot>Failed</Badge>
								{:else}
									<Badge tone="neutral" dot>{app.status}</Badge>
								{/if}
								{#if app.autoDeploy}
									<Badge tone="info">Auto-Deploy ON</Badge>
								{/if}
							</div>
							<div class="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[11px]" style="color: var(--text-secondary);">
								<a
									href="https://{app.domain}"
									target="_blank"
									rel="noreferrer"
									class="inline-flex items-center gap-1 hover:underline"
									style="color: var(--accent);"
								>
									{app.domain}
									<ExternalLink size={11} />
								</a>
								<span>{app.repoUrl}</span>
								<span>branch: <strong>{app.branch}</strong></span>
								{#if app.lastCommitSha}
									<span>commit: <strong>{app.lastCommitSha}</strong></span>
								{/if}
							</div>
						</div>

						<div class="flex flex-wrap items-center gap-1.5 shrink-0">
							<button
								type="button"
								class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
								disabled={gitAppsStore.busyAppId === app.id}
								onclick={() => void gitAppsStore.deploy(app)}
							>
								<Rocket size={12} class={gitAppsStore.busyAppId === app.id ? 'animate-spin' : ''} />
								Deploy
							</button>
							{#if app.runtime !== 'static'}
								{#if app.status === 'running'}
									<button
										type="button"
										class="vp-btn vp-btn-secondary p-1.5"
										title="Restart runtime"
										aria-label="Restart {app.name}"
										disabled={gitAppsStore.busyAppId === app.id}
										onclick={() => void gitAppsStore.control(app, 'restart')}
									>
										<RotateCw size={13} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Stop runtime"
										aria-label="Stop {app.name}"
										disabled={gitAppsStore.busyAppId === app.id}
										onclick={() => void gitAppsStore.control(app, 'stop')}
									>
										<Square size={13} />
									</button>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-secondary p-1.5"
										title="Start runtime"
										aria-label="Start {app.name}"
										disabled={gitAppsStore.busyAppId === app.id}
										onclick={() => void gitAppsStore.control(app, 'start')}
									>
										<Play size={13} />
									</button>
								{/if}
							{/if}
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
								onclick={() => void openEnvEditor(app)}
							>
								<FileCode2 size={12} />
								.env ({app.envKeysCount})
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
								onclick={() => (logsApp = app)}
							>
								<ScrollText size={12} />
								Logs ({app.deployments.length})
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
								onclick={() => {
									webhookApp = app;
									revealedSecret = null;
								}}
							>
								<Webhook size={12} />
								Webhook
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="Delete {app.name}"
								onclick={() => void handleDelete(app)}
							>
								<Trash2 size={13} />
							</button>
						</div>
					</div>

					<div
						class="flex flex-wrap items-center justify-between gap-2 border-t pt-2.5 font-mono text-[11px]"
						style="border-color: var(--border-subtle); color: var(--text-muted);"
					>
						<span>Unit: {app.systemdUnit} · Dir: {app.appDir}</span>
						<span>Last deploy: {app.lastDeployedAt ?? 'Not deployed yet'}</span>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<!-- Add Git App Modal -->
<Modal
	open={addOpen}
	title="Deploy Git Application"
	subtitle="Automatically clones repository, writes chmod 0600 .env, configures systemd + Nginx reverse proxy & ACME SSL, and issues an HMAC-SHA256 push webhook."
	size="lg"
	onclose={() => (addOpen = false)}
>
	<form id="create-git-app-form" onsubmit={handleCreateApp} class="space-y-3.5 text-xs">
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 font-medium">
				<span>Application Name</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus bind:value={appName} placeholder="My Next.js App" class="vp-input w-full" />
			</label>
			<label class="block space-y-1 font-medium">
				<span>Runtime Preset</span>
				<select class="vp-input w-full" bind:value={appRuntime} onchange={onRuntimeChange}>
					{#each Object.entries(RUNTIME_PRESETS) as [key, info] (key)}
						<option value={key}>{info.label}</option>
					{/each}
				</select>
			</label>
		</div>

		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block space-y-1 font-medium sm:col-span-2">
				<span>Git Repository URL (HTTPS or Private SSH git@...)</span>
				<input
					type="text"
					required
					bind:value={appRepo}
					placeholder="https://github.com/org/repo.git or git@github.com:org/private.git"
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Branch</span>
				<input type="text" required bind:value={appBranch} placeholder="main" class="vp-input w-full font-mono" />
			</label>
		</div>

		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block space-y-1 font-medium sm:col-span-2">
				<span>Domain (Nginx Reverse Proxy)</span>
				<input type="text" required bind:value={appDomain} placeholder="app.yourdomain.com" class="vp-input w-full font-mono" />
			</label>
			{#if appRuntime === 'static'}
				<label class="block space-y-1 font-medium">
					<span>Publish Output Dir</span>
					<input type="text" bind:value={appStaticDir} placeholder="dist" class="vp-input w-full font-mono" />
				</label>
			{:else}
				<label class="block space-y-1 font-medium">
					<span>Local Port (127.0.0.1)</span>
					<input type="number" min="1024" max="65535" bind:value={appPort} class="vp-input w-full font-mono" />
				</label>
			{/if}
		</div>

		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 font-medium">
				<span>Build Command</span>
				<input type="text" bind:value={appBuildCmd} class="vp-input w-full font-mono" />
			</label>
			{#if appRuntime !== 'static'}
				<label class="block space-y-1 font-medium">
					<span>Start Command (systemd ExecStart)</span>
					<input type="text" bind:value={appStartCmd} class="vp-input w-full font-mono" />
				</label>
			{/if}
		</div>

		<label class="block space-y-1 font-medium">
			<span>Initial .env Variables (stored chmod 0600)</span>
			<textarea
				rows="3"
				bind:value={appEnvInitial}
				spellcheck="false"
				class="vp-input w-full font-mono text-xs"
			></textarea>
		</label>

		<div class="flex flex-wrap items-center gap-5">
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={appAutoSsl} class="size-4 accent-indigo-500" />
				<span>Enable Nginx TLS 1.3 + ACME HTTP-01</span>
			</label>
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={appAutoDeploy} class="size-4 accent-indigo-500" />
				<span>Auto-redeploy on Git push webhook</span>
			</label>
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={appDeployNow} class="size-4 accent-indigo-500" />
				<span>Clone &amp; build immediately</span>
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="create-git-app-form" class="vp-btn vp-btn-primary" disabled={creating}>
			{#if creating}
				<RefreshCw size={13} class="animate-spin" />
				Deploying…
			{:else}
				<Rocket size={13} />
				Create &amp; Wire App
			{/if}
		</button>
	{/snippet}
</Modal>

<!-- .env Editor Modal -->
<Modal
	open={envApp !== null}
	title={envApp ? `.env Secrets — ${envApp.name}` : '.env Secrets'}
	subtitle="Stored chmod 0600 outside public webroot and automatically injected via systemd EnvironmentFile."
	size="lg"
	onclose={() => (envApp = null)}
>
	<textarea
		bind:value={envBuffer}
		rows="14"
		spellcheck="false"
		placeholder="DATABASE_URL=postgres://...\nAPI_SECRET=..."
		class="w-full rounded-lg border p-3.5 font-mono text-xs leading-relaxed focus:outline-none"
		style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
	></textarea>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (envApp = null)}>
			{t('common.cancel')}
		</button>
		<button type="button" class="vp-btn vp-btn-primary" disabled={savingEnv} onclick={() => void handleSaveEnv()}>
			<Save size={13} />
			{savingEnv ? 'Saving…' : 'Save .env (0600)'}
		</button>
	{/snippet}
</Modal>

<!-- Build & Deploy Logs Modal -->
<Modal
	open={logsApp !== null}
	title={logsApp ? `Deploy Logs — ${logsApp.name}` : 'Deploy Logs'}
	subtitle={logsApp ? `${logsApp.repoUrl} (${logsApp.branch})` : undefined}
	size="lg"
	onclose={() => (logsApp = null)}
>
	{#if logsApp}
		{#if logsApp.deployments.length === 0}
			<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
				No deployments run yet. Click <strong>Deploy</strong> to run your first clone &amp; build.
			</p>
		{:else}
			<div class="space-y-4">
				{#each logsApp.deployments.slice(0, 5) as dep (dep.id)}
					<div class="space-y-1.5">
						<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
							<div class="flex items-center gap-2 font-mono">
								<Badge tone={dep.status === 'ok' ? 'ok' : 'danger'} dot>{dep.status.toUpperCase()}</Badge>
								<span>{dep.commitSha}</span>
								<Badge tone="neutral">{dep.trigger}</Badge>
							</div>
							<span class="font-mono text-[11px]" style="color: var(--text-muted);">
								{dep.timestamp} · {dep.durationMs} ms
							</span>
						</div>
						<div
							class="max-h-60 overflow-auto rounded-lg border p-3 font-mono text-[11px] leading-relaxed"
							style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
						>
							{#each dep.lines as line, idx (idx)}
								<div class="whitespace-pre-wrap break-all">{line}</div>
							{/each}
						</div>
					</div>
				{/each}
			</div>
		{/if}
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (logsApp = null)}>
			{t('common.close')}
		</button>
	{/snippet}
</Modal>

<!-- Auto-Deploy HMAC Webhook Modal -->
<Modal
	open={webhookApp !== null}
	title={webhookApp ? `Git Push Auto-Deploy Webhook — ${webhookApp.name}` : 'Webhook'}
	subtitle="Add this URL and HMAC-SHA256 secret to GitHub (Webhooks) or GitLab (X-Gitlab-Token) to auto-redeploy on every push."
	onclose={() => {
		webhookApp = null;
		revealedSecret = null;
	}}
>
	{#if webhookApp}
		<div class="space-y-3.5 text-xs">
			<div class="space-y-1">
				<span class="font-medium">Payload URL (POST · application/json)</span>
				<div class="flex items-center gap-2">
					<code class="flex-1 truncate rounded-lg border px-2.5 py-2 font-mono text-[11px]" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
						{fullWebhookUrl(webhookApp)}
					</code>
					<button
						type="button"
						class="vp-btn vp-btn-secondary px-2.5 py-1.5 text-xs"
						onclick={() => webhookApp && void copyText(fullWebhookUrl(webhookApp), 'Webhook URL')}
					>
						<Copy size={12} />
						Copy
					</button>
				</div>
			</div>

			<div class="space-y-1">
				<span class="font-medium">HMAC-SHA256 Secret (Header: X-Hub-Signature-256 / X-Gitlab-Token)</span>
				{#if revealedSecret}
					<div class="rounded-lg border p-3 space-y-2" style="border-color: var(--ok); background: var(--ok-soft);">
						<p class="font-semibold" style="color: var(--ok);">Copy this secret now (shown once):</p>
						<div class="flex items-center gap-2">
							<code class="flex-1 break-all font-mono text-[11px] font-semibold">{revealedSecret}</code>
							<button
								type="button"
								class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
								onclick={() => revealedSecret && void copyText(revealedSecret, 'Webhook secret')}
							>
								<Copy size={12} />
								Copy
							</button>
						</div>
					</div>
				{:else}
					<div class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
						<code class="font-mono text-[11px]">{webhookApp.webhookPrefix}</code>
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
							onclick={async () => {
								if (!webhookApp) return;
								revealedSecret = await gitAppsStore.rotateWebhook(webhookApp);
							}}
						>
							<RotateCw size={12} />
							Rotate Secret
						</button>
					</div>
				{/if}
			</div>
		</div>
	{/if}
	{#snippet footer()}
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			onclick={() => {
				webhookApp = null;
				revealedSecret = null;
			}}
		>
			Done
		</button>
	{/snippet}
</Modal>
