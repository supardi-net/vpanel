<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Layers, Plus, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let stackName = $state('');
	let composeYaml = $state('');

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

	function handleDeploy(e: SubmitEvent) {
		e.preventDefault();
		if (!stackName.trim() || !composeYaml.trim()) return;
		panelStore.deployDockerStack({ name: stackName, composeYaml });
		stackName = '';
		composeYaml = '';
		addOpen = false;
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
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							style="color: var(--danger);"
							aria-label="Remove stack {stack.name}"
							onclick={async () => {
								const ok = await confirmStore.ask({
									title: 'Remove Docker Compose Stack?',
									description:
										'Tears down all services in this Compose stack and removes its stack definition.',
									target: `${stack.name} (${stack.servicesCount} services)`,
									consequence:
										'All containers belonging to this stack will be stopped and removed immediately.',
									confirmLabel: 'Hold to Remove Stack',
									mode: 'hold'
								});
								if (ok) panelStore.removeDockerStack(stack.id);
							}}
						>
							<Trash2 size={14} />
						</button>
					</div>
					<p class="font-mono text-[11px]" style="color: var(--text-muted);">
						{stack.servicesCount} service(s) · Updated {stack.updatedAt}
					</p>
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
		<button type="submit" form="deploy-stack-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Deploy Stack
		</button>
	{/snippet}
</Modal>
