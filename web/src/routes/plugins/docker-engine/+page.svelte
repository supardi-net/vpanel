<script lang="ts">
	import { goto } from '$app/navigation';
	import { pullLiveDockerImage } from '#lib/api/client';
	import type { DockerContainer } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Box,
		ChevronRight,
		Download,
		Play,
		Plus,
		RotateCw,
		ShieldCheck,
		Square,
		Trash2
	} from '@lucide/svelte';

	let addOpen = $state(false);
	let pullingId = $state<string | null>(null);
	let name = $state('');
	let image = $state('nginx:alpine');
	let ports = $state('127.0.0.1:8088->80/tcp');
	let memoryLimitMb = $state(256);
	let restartPolicy = $state<DockerContainer['restartPolicy']>('unless-stopped');
	let readOnlyRootFs = $state(true);
	let nonRootUser = $state(true);

	const runningCount = $derived(
		panelStore.docker.containers.filter((c) => c.status === 'running').length
	);
	const totalRamMb = $derived(
		panelStore.docker.containers.reduce((sum, c) => sum + c.memoryMb, 0)
	);

	async function handlePullImage(c: DockerContainer) {
		if (pullingId) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			pullingId = c.id;
			const res = await pullLiveDockerImage(
				panelStore.liveApiBase,
				c.image,
				panelStore.liveNodeId()
			);
			pullingId = null;
			if (!res.ok) {
				toastStore.push(`Pull failed for ${c.image}`, {
					description: res.message,
					tone: 'danger'
				});
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(`Pulled latest image ${c.image}`, {
				description: `Restart or redeploy "${c.name}" to apply the updated image.`,
				tone: 'ok'
			});
			return;
		}
		toastStore.push(`Pulled latest image ${c.image}`, { tone: 'ok' });
	}

	async function handleDeploy(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !image.trim()) return;
		const created = panelStore.addDockerContainer({
			name,
			image,
			ports,
			memoryLimitMb,
			restartPolicy,
			readOnlyRootFs,
			nonRootUser
		});
		name = '';
		addOpen = false;
		if (created) {
			await goto(`/plugins/docker-engine/containers/${encodeURIComponent(created.name)}`);
		}
	}
</script>

<div class="space-y-5">
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Containers</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{runningCount} / {panelStore.docker.containers.length}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Running</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Compose Stacks</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.docker.stacks.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Declarative YAML</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Container Memory</p>
			<p class="mt-1 font-mono text-xl font-semibold">{totalRamMb} MB</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Hard cgroup caps active</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Log Rotation</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{panelStore.docker.security.logMaxSizeMb}M × {panelStore.docker.security.logMaxFiles}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Disk-safe defaults</p>
		</div>
	</section>

	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Containers</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Click any container to inspect live logs, masked secrets, and cgroup/security caps.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Deploy Container
		</button>
	</div>

	{#if panelStore.docker.containers.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Box size={24} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No containers running</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Deploy First Container
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each panelStore.docker.containers as c (c.id)}
				<article class="vp-card p-4">
					<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
						<div class="min-w-0 space-y-2">
							<div class="flex flex-wrap items-center gap-2">
								<a
									href="/plugins/docker-engine/containers/{encodeURIComponent(c.name)}"
									class="font-mono text-sm font-semibold hover:underline"
								>
									{c.name}
								</a>
								<Badge tone={c.status === 'running' ? 'ok' : 'neutral'} dot>{c.status}</Badge>
								{#if c.stackName}
									<Badge tone="accent">stack: {c.stackName}</Badge>
								{/if}
							</div>

							<div
								class="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-xs"
								style="color: var(--text-secondary);"
							>
								<span>{c.image}</span>
								<span>Ports: {c.ports}</span>
								<span>CPU {c.cpuPercent}% · RAM {c.memoryMb}/{c.memoryLimitMb} MB</span>
							</div>

							<div class="flex flex-wrap gap-1.5 font-mono text-[10px]">
								{#if c.nonRootUser}
									<span
										class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
										style="background: var(--ok-soft); color: var(--ok);"
									>
										<ShieldCheck size={10} /> Non-Root
									</span>
								{/if}
								{#if c.readOnlyRootFs}
									<span
										class="rounded px-1.5 py-0.5 font-semibold"
										style="background: var(--info-soft); color: var(--info);"
									>
										Read-Only FS
									</span>
								{/if}
								<span
									class="rounded px-1.5 py-0.5"
									style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
								>
									restart: {c.restartPolicy}
								</span>
							</div>
						</div>

						<div class="flex shrink-0 items-center gap-1">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label="Pull latest image for {c.name}"
								title="Pull latest image ({c.image})"
								disabled={pullingId === c.id}
								onclick={() => void handlePullImage(c)}
							>
								<Download size={14} class={pullingId === c.id ? 'animate-pulse' : ''} />
							</button>
							{#if c.status === 'running'}
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Restart {c.name}"
									onclick={() => panelStore.controlDockerContainer(c.id, 'restart')}
								>
									<RotateCw size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Stop {c.name}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Stop Docker Container?',
											description:
												'Sends SIGTERM to stop this running container. Active requests handled by it will be interrupted.',
											target: `${c.name} (${c.image})`,
											confirmLabel: 'Stop Container',
											tone: 'warn'
										});
										if (ok) panelStore.controlDockerContainer(c.id, 'stop');
									}}
								>
									<Square size={14} />
								</button>
							{:else}
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
									onclick={() => panelStore.controlDockerContainer(c.id, 'start')}
								>
									<Play size={12} />
									Start
								</button>
							{/if}
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="Remove {c.name}"
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Remove Docker Container Permanently?',
										description:
											'Stops and deletes this container along with any writable container layer not stored on a named volume.',
										target: `${c.name} (${c.image})`,
										consequence:
											'Unsaved container filesystem changes will be permanently lost.',
										confirmLabel: 'Hold to Remove Container',
										mode: 'hold'
									});
									if (ok) panelStore.controlDockerContainer(c.id, 'remove');
								}}
							>
								<Trash2 size={14} />
							</button>
							<a
								href="/plugins/docker-engine/containers/{encodeURIComponent(c.name)}"
								class="vp-btn vp-btn-secondary"
							>
								<span>Inspect</span>
								<ChevronRight size={14} />
							</a>
						</div>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<Modal
	open={addOpen}
	title="Deploy Hardened Container"
	subtitle="Defaults to localhost port binding, cgroup memory limit, and non-root execution."
	onclose={() => (addOpen = false)}
>
	<form id="deploy-container-form" onsubmit={handleDeploy} class="space-y-4">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Container Name</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus bind:value={name} placeholder="my-web-app" class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Image</span>
				<input type="text" required bind:value={image} class="vp-input w-full font-mono" />
			</label>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
			<label class="block space-y-1.5 text-xs font-medium sm:col-span-2">
				<span>Port Mapping</span>
				<input type="text" bind:value={ports} placeholder="127.0.0.1:8080->8080/tcp" class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Memory Cap (MB)</span>
				<input type="number" min="64" max="16384" bind:value={memoryLimitMb} class="vp-input w-full font-mono" />
			</label>
		</div>

		<label class="block max-w-xs space-y-1.5 text-xs font-medium">
			<span>Restart Policy</span>
			<select bind:value={restartPolicy} class="vp-input w-full font-mono">
				<option value="unless-stopped">unless-stopped (Recommended)</option>
				<option value="always">always</option>
				<option value="no">no</option>
			</select>
		</label>

		<div class="space-y-2 pt-1 text-xs">
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={nonRootUser} class="size-4 accent-indigo-500" />
				<span>Drop root privileges (`no-new-privileges` + non-root UID)</span>
			</label>
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={readOnlyRootFs} class="size-4 accent-indigo-500" />
				<span>Mount root filesystem as read-only (`--read-only`)</span>
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="deploy-container-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Deploy Container
		</button>
	{/snippet}
</Modal>
