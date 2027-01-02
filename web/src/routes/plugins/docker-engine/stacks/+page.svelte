<script lang="ts">
	import {
		controlLiveDockerStack,
		deleteLiveDockerStack,
		deployLiveDockerStack,
		fetchLiveDockerStackEnv,
		saveLiveDockerStackEnv,
		updateLiveDockerStack
	} from '#lib/api/client';
	import type { DockerStack } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { FolderOpen, KeyRound, Layers, Pencil, Play, Plus, Save, Square, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let stackName = $state('');
	let composeYaml = $state('');
	let deploying = $state(false);

	let editingStack = $state<DockerStack | null>(null);
	let editYaml = $state('');
	let savingEdit = $state(false);
	let busyStackId = $state<string | null>(null);

	let envStack = $state<DockerStack | null>(null);
	let envPath = $state('');
	let envContent = $state('');
	let loadingEnv = $state(false);
	let savingEnv = $state(false);

	const templates = [
		{
			label: 'Uptime Kuma',
			name: 'uptime-kuma',
			yaml: `services:\n  uptime-kuma:\n    image: louislam/uptime-kuma:1\n    restart: unless-stopped\n    ports:\n      - "127.0.0.1:3001:3001"\n    volumes:\n      - kuma-data:/app/data`
		},
		{
			label: 'Umami Analytics',
			name: 'umami',
			yaml: `services:\n  umami:\n    image: ghcr.io/umami-software/umami:postgresql-latest\n    restart: unless-stopped\n    ports:\n      - "127.0.0.1:3002:3000"`
		},
		{
			label: 'MinIO S3',
			name: 'minio-s3',
			yaml: `services:\n  minio:\n    image: minio/minio:latest\n    command: server /data --console-address ":9001"\n    restart: unless-stopped\n    ports:\n      - "127.0.0.1:9000:9000"\n      - "127.0.0.1:9001:9001"`
		}
	];

	async function handleDeploy(e: SubmitEvent) {
		e.preventDefault();
		if (!stackName.trim() || !composeYaml.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			deploying = true;
			const res = await deployLiveDockerStack(
				panelStore.liveApiBase,
				{ name: stackName.trim(), composeYaml },
				panelStore.liveNodeId()
			);
			deploying = false;
			if (!res.ok) {
				toastStore.push('Stack deploy rejected', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			stackName = '';
			composeYaml = '';
			addOpen = false;
			return;
		}
		panelStore.deployDockerStack({ name: stackName, composeYaml });
		stackName = '';
		composeYaml = '';
		addOpen = false;
	}

	async function handleSaveStackYaml(redeploy: boolean) {
		if (!editingStack || !editYaml.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingEdit = true;
			const res = await updateLiveDockerStack(
				panelStore.liveApiBase,
				editingStack.id,
				{ composeYaml: editYaml, redeploy },
				panelStore.liveNodeId()
			);
			savingEdit = false;
			if (!res.ok) {
				toastStore.push('Stack update rejected', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			editingStack = null;
			return;
		}
		editingStack.composeYaml = editYaml;
		toastStore.push(`Updated compose.yml for ${editingStack.name}`, { tone: 'ok' });
		editingStack = null;
	}

	async function openEnvEditor(stack: DockerStack) {
		envStack = stack;
		envPath = stack.sourcePath
			? stack.sourcePath.replace(/[^/]+$/, '.env')
			: `/var/lib/vpanel/plugins/installed/docker-engine/data/stacks/${stack.name}/.env`;
		envContent = '';
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingEnv = true;
			const res = await fetchLiveDockerStackEnv(
				panelStore.liveApiBase,
				stack.id,
				panelStore.liveNodeId()
			);
			loadingEnv = false;
			if (res.ok) {
				if (res.envPath) envPath = res.envPath;
				envContent = res.envContent;
			} else if (res.message) {
				toastStore.push('Could not load .env', { description: res.message, tone: 'warn' });
			}
		} else {
			envContent = `# Environment variables for ${stack.name}\nNODE_ENV=production\n`;
		}
	}

	async function handleSaveStackEnv(redeploy: boolean) {
		if (!envStack) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingEnv = true;
			const res = await saveLiveDockerStackEnv(
				panelStore.liveApiBase,
				envStack.id,
				{ envContent, redeploy },
				panelStore.liveNodeId()
			);
			savingEnv = false;
			if (!res.ok) {
				toastStore.push('Failed saving .env', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			envStack = null;
			return;
		}
		toastStore.push(`Saved .env for ${envStack.name}`, { tone: 'ok' });
		envStack = null;
	}

	async function handleStackAction(stack: DockerStack, action: 'up' | 'down') {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			busyStackId = stack.id;
			const res = await controlLiveDockerStack(
				panelStore.liveApiBase,
				stack.id,
				action,
				panelStore.liveNodeId()
			);
			busyStackId = null;
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: res.ok ? 'ok' : 'danger' });
			return;
		}
		toastStore.push(`Stack ${stack.name}: docker compose ${action}`, { tone: 'ok' });
	}

	async function handleRemoveStack(stack: DockerStack) {
		const ok = await confirmStore.ask({
			title: 'Remove Docker Compose Stack?',
			description: 'Tears down all services (docker compose down) and removes compose.yml from disk.',
			target: `${stack.name} (${stack.servicesCount} services)`,
			consequence: 'All containers belonging to this stack will be stopped and removed immediately.',
			confirmLabel: 'Hold to Remove Stack',
			mode: 'hold'
		});
		if (!ok) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveDockerStack(panelStore.liveApiBase, stack.id, panelStore.liveNodeId());
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: res.ok ? 'info' : 'danger' });
			return;
		}
		panelStore.removeDockerStack(stack.id);
	}
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Docker Compose Stacks</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Deploy multi-service stacks from beginner templates or paste your own `compose.yaml`.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Deploy Compose Stack
		</button>
	</div>

	<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
		{#each panelStore.docker.stacks as stack (stack.id)}
			<article class="vp-card flex flex-col justify-between p-4">
				<div class="space-y-2.5">
					<div class="flex items-start justify-between gap-2">
						<div class="flex items-center gap-2">
							<Layers size={16} style="color: var(--accent);" />
							<h4 class="font-mono text-sm font-semibold">{stack.name}</h4>
							<Badge tone="ok" dot>{stack.status}</Badge>
						</div>
						<div class="flex items-center gap-1">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label="Edit .env for {stack.name}"
								title="Edit .env (0600)"
								onclick={() => void openEnvEditor(stack)}
							>
								<KeyRound size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label="Edit YAML for {stack.name}"
								title="Edit compose.yml"
								onclick={() => {
									editingStack = stack;
									editYaml = stack.composeYaml;
								}}
							>
								<Pencil size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								disabled={busyStackId === stack.id}
								aria-label="Start stack {stack.name}"
								title="docker compose up -d"
								onclick={() => void handleStackAction(stack, 'up')}
							>
								<Play size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								disabled={busyStackId === stack.id}
								aria-label="Stop stack {stack.name}"
								title="docker compose down"
								onclick={() => void handleStackAction(stack, 'down')}
							>
								<Square size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="Remove stack {stack.name}"
								onclick={() => void handleRemoveStack(stack)}
							>
								<Trash2 size={14} />
							</button>
						</div>
					</div>
					<p class="font-mono text-[11px]" style="color: var(--text-muted);">
						{stack.servicesCount} service(s) · Updated {stack.updatedAt}
					</p>
					{#if stack.sourcePath}
						<p
							class="flex items-center gap-1.5 truncate font-mono text-[11px]"
							style="color: var(--text-secondary);"
							title={stack.sourcePath}
						>
							<FolderOpen size={12} class="shrink-0" style="color: var(--text-muted);" />
							<span class="truncate">{stack.sourcePath}</span>
						</p>
					{/if}
					<pre
						class="max-h-40 overflow-auto rounded-lg border p-3 font-mono text-[11px]"
						style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
					>{stack.composeYaml}</pre>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal
	open={addOpen}
	title="Deploy Compose Stack"
	subtitle="Pick a beginner template or write custom Docker Compose v2 YAML."
	size="lg"
	onclose={() => (addOpen = false)}
>
	<form id="deploy-stack-form" onsubmit={handleDeploy} class="space-y-4">
		<div class="space-y-1.5">
			<span class="block text-xs font-medium">1-Click Starter Templates</span>
			<div class="flex flex-wrap gap-1.5">
				{#each templates as tpl (tpl.name)}
					<button
						type="button"
						class="rounded-md border px-2.5 py-1 text-xs"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
						onclick={() => {
							stackName = tpl.name;
							composeYaml = tpl.yaml;
						}}
					>
						+ {tpl.label}
					</button>
				{/each}
			</div>
		</div>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>Stack Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={stackName} placeholder="analytics-stack" class="vp-input w-full font-mono" />
		</label>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>compose.yaml</span>
			<textarea
				rows="10"
				required
				spellcheck="false"
				bind:value={composeYaml}
				class="w-full rounded-lg border p-3 font-mono text-xs"
				style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
			></textarea>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="deploy-stack-form" class="vp-btn vp-btn-primary" disabled={deploying}>
			<Plus size={14} />
			{deploying ? 'Deploying…' : 'Deploy Stack'}
		</button>
	{/snippet}
</Modal>

<Modal
	open={editingStack !== null}
	title={editingStack ? `Edit compose.yml — ${editingStack.name}` : 'Edit Compose Stack'}
	subtitle="Validates YAML security policies (blocks privileged: true when enforced) and saves to disk."
	size="lg"
	onclose={() => (editingStack = null)}
>
	<textarea
		rows="14"
		spellcheck="false"
		bind:value={editYaml}
		class="w-full rounded-lg border p-3 font-mono text-xs leading-relaxed"
		style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
	></textarea>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingStack = null)}>
			{t('common.cancel')}
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			disabled={savingEdit}
			onclick={() => void handleSaveStackYaml(false)}
		>
			<Save size={13} />
			Save YAML
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			disabled={savingEdit}
			onclick={() => void handleSaveStackYaml(true)}
		>
			<Play size={13} />
			{savingEdit ? 'Deploying…' : 'Save & Redeploy (up -d)'}
		</button>
	{/snippet}
</Modal>

<Modal
	open={envStack !== null}
	title={envStack ? `Edit .env — ${envStack.name}` : 'Edit Stack .env'}
	subtitle={envPath ? `File: ${envPath} (saved with chmod 0600)` : 'Saved with chmod 0600 next to compose.yml'}
	size="lg"
	onclose={() => (envStack = null)}
>
	{#if loadingEnv}
		<p class="py-8 text-center text-xs" style="color: var(--text-muted);">Loading .env…</p>
	{:else}
		<textarea
			rows="12"
			spellcheck="false"
			placeholder="KEY=value"
			bind:value={envContent}
			class="w-full rounded-lg border p-3 font-mono text-xs leading-relaxed"
			style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
		></textarea>
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (envStack = null)}>
			{t('common.cancel')}
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			disabled={savingEnv || loadingEnv}
			onclick={() => void handleSaveStackEnv(false)}
		>
			<Save size={13} />
			Save .env
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			disabled={savingEnv || loadingEnv}
			onclick={() => void handleSaveStackEnv(true)}
		>
			<Play size={13} />
			{savingEnv ? 'Deploying…' : 'Save & Redeploy (up -d)'}
		</button>
	{/snippet}
</Modal>
