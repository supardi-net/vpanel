<script lang="ts">
	import {
		deleteLiveDockerImage,
		deleteLiveDockerVolume,
		pullLiveDockerImage
	} from '#lib/api/client';
	import type { DockerImage } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowUpCircle,
		CheckCircle2,
		Download,
		RefreshCw,
		Search,
		ShieldAlert,
		ShieldCheck,
		Trash2
	} from '@lucide/svelte';

	let inspectingImageId = $state<string | null>(null);
	let pullOpen = $state(false);
	let pullImageRef = $state('');
	let pulling = $state(false);

	async function handlePullImage(e: SubmitEvent) {
		e.preventDefault();
		const ref = pullImageRef.trim();
		if (!ref) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			pulling = true;
			const res = await pullLiveDockerImage(
				panelStore.liveApiBase,
				ref,
				panelStore.liveNodeId()
			);
			pulling = false;
			if (!res.ok) {
				toastStore.push('Image pull failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			pullImageRef = '';
			pullOpen = false;
			return;
		}
		toastStore.push(`Pulled Docker image ${ref}`, { tone: 'ok' });
		pullImageRef = '';
		pullOpen = false;
	}

	async function handleDeleteImage(img: DockerImage) {
		const ok = await confirmStore.ask({
			title: 'Delete Docker Image?',
			description: 'Removes this image from the local Docker Engine storage.',
			target: `${img.repository}:${img.tag} (${img.sizeMb} MB)`,
			confirmLabel: 'Delete Image'
		});
		if (!ok) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveDockerImage(
				panelStore.liveApiBase,
				img.id,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Cannot delete image', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		panelStore.docker.images = panelStore.docker.images.filter((i) => i.id !== img.id);
		toastStore.push(`Removed ${img.repository}:${img.tag}`, { tone: 'info' });
	}

	async function handleDeleteVolume(name: string) {
		const ok = await confirmStore.ask({
			title: 'Delete Docker Volume Permanently?',
			description: 'Permanently erases all data inside this unmounted Docker volume.',
			target: name,
			consequence: 'Volume data cannot be recovered after deletion.',
			confirmLabel: 'Hold to Delete Volume',
			mode: 'hold'
		});
		if (!ok) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveDockerVolume(
				panelStore.liveApiBase,
				name,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Cannot delete volume', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		panelStore.docker.volumes = panelStore.docker.volumes.filter((v) => v.name !== name);
		toastStore.push(`Removed volume ${name}`, { tone: 'info' });
	}

	const images = $derived(panelStore.docker.images);
	const inspectingImage = $derived<DockerImage | null>(
		inspectingImageId ? images.find((i) => i.id === inspectingImageId) ?? null : null
	);

	const reclaimableMb = $derived(
		images.filter((i) => !i.inUse).reduce((s, i) => s + i.sizeMb, 0) +
			panelStore.docker.volumes.filter((v) => !v.inUse).reduce((s, v) => s + v.sizeMb, 0)
	);

	const activeCriticalCves = $derived(
		images.filter((i) => i.inUse).reduce((s, i) => s + (i.scan?.critical ?? 0), 0)
	);
	const activeHighCves = $derived(
		images.filter((i) => i.inUse).reduce((s, i) => s + (i.scan?.high ?? 0), 0)
	);
	const cosignVerifiedCount = $derived(
		images.filter((i) => i.scan?.signedCosign).length
	);
</script>

<div class="space-y-6">
	<!-- Header Actions -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Images, Trivy CVE Audit &amp; Volumes</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Scan container layers for OS/library CVEs, leaked secrets, root-user misconfigs, and Cosign signatures.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 self-start sm:self-auto">
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => (pullOpen = true)}
			>
				<Download size={14} />
				Pull Image
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => panelStore.scanDockerImages()}
			>
				<RefreshCw size={14} />
				Scan All Images (Trivy)
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-danger"
				disabled={reclaimableMb === 0}
				onclick={async () => {
					const ok = await confirmStore.ask({
						title: 'Prune Unused Docker Images & Volumes?',
						description:
							'Permanently removes all dangling/unused images and unmounted Docker volumes to reclaim disk space.',
						target: `${reclaimableMb} MB reclaimable`,
						consequence:
							'Data stored in unattached volumes will be permanently erased and cannot be recovered.',
						confirmLabel: 'Hold to Prune All',
						mode: 'hold'
					});
					if (ok) panelStore.pruneDockerUnused();
				}}
			>
				<Trash2 size={14} />
				Prune Unused ({reclaimableMb} MB)
			</button>
		</div>
	</div>

	<!-- Image Audit KPI Row -->
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Critical CVEs (In Use)</p>
			<p
				class="mt-1 font-mono text-xl font-semibold"
				style="color: {activeCriticalCves > 0 ? 'var(--danger)' : 'var(--ok)'};"
			>
				{activeCriticalCves}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				{activeCriticalCves > 0 ? 'Flagged in Security Center' : 'All active images clean'}
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">High CVEs (In Use)</p>
			<p
				class="mt-1 font-mono text-xl font-semibold"
				style="color: {activeHighCves > 0 ? 'var(--warn)' : 'var(--ok)'};"
			>
				{activeHighCves}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">OS + App packages</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Cosign Signed</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{cosignVerifiedCount} / {images.length}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Sigstore provenance</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Scanner Engine</p>
			<p class="mt-1 font-mono text-xl font-semibold">Trivy</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Lightweight single binary</p>
		</div>
	</section>

	<!-- Images Table -->
	<div class="space-y-3">
		<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--text-muted);">
			Images ({images.length})
		</h4>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Docker images" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Repository &amp; Tag</th>
						<th>Security Audit (CVE)</th>
						<th>Supply Chain</th>
						<th>Size / Status</th>
						<th class="text-right">Actions</th>
					</tr>
				</thead>
				<tbody>
					{#each images as img (img.id)}
						<tr>
							<th scope="row">
								<div class="font-mono text-xs font-semibold">{img.repository}</div>
								<div class="mt-0.5 flex items-center gap-1.5 font-mono text-[11px] font-normal" style="color: var(--text-secondary);">
									<span>:{img.tag}</span>
									<span style="color: var(--text-muted);">· {img.createdAt}</span>
								</div>
							</th>
							<td>
								{#if img.scan}
									<div class="flex flex-wrap items-center gap-1.5">
										{#if img.scan.critical > 0}
											<Badge tone="danger" dot>{img.scan.critical} Critical</Badge>
										{/if}
										{#if img.scan.high > 0}
											<Badge tone="warn">{img.scan.high} High</Badge>
										{/if}
										{#if img.scan.critical === 0 && img.scan.high === 0}
											<Badge tone="ok" dot>Clean (0 Crit/High)</Badge>
										{/if}
									</div>
									<p class="mt-1 font-mono text-[10px]" style="color: var(--text-muted);">
										Scanned: {img.scan.scannedAt}
									</p>
								{:else}
									<Badge tone="neutral">Not scanned</Badge>
								{/if}
							</td>
							<td>
								{#if img.scan}
									<div class="flex flex-wrap items-center gap-1.5 text-[11px]">
										{#if img.scan.signedCosign}
											<span class="inline-flex items-center gap-1 font-medium" style="color: var(--ok);">
												<ShieldCheck size={12} /> Cosign
											</span>
										{:else}
											<span class="inline-flex items-center gap-1 font-medium" style="color: var(--warn);">
												<ShieldAlert size={12} /> Unsigned
											</span>
										{/if}
										{#if img.scan.runsAsRoot}
											<Badge tone="warn">USER root</Badge>
										{/if}
									</div>
								{/if}
							</td>
							<td>
								<div class="font-mono text-xs" style="color: var(--text-secondary);">{img.sizeMb} MB</div>
								<div class="mt-1">
									<Badge tone={img.inUse ? 'ok' : 'neutral'}>{img.inUse ? 'In Use' : 'Unused'}</Badge>
								</div>
							</td>
							<td>
								<div class="flex items-center justify-end gap-1.5">
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
										onclick={() => (inspectingImageId = img.id)}
									>
										<Search size={12} />
										Inspect Audit
									</button>
									{#if img.scan?.recommendedTag}
										<button
											type="button"
											class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
											onclick={() => panelStore.patchDockerImage(img.id)}
										>
											<ArrowUpCircle size={12} />
											Patch → :{img.scan.recommendedTag}
										</button>
									{/if}
									{#if !img.inUse}
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											style="color: var(--danger);"
											aria-label="Delete image {img.repository}:{img.tag}"
											onclick={() => void handleDeleteImage(img)}
										>
											<Trash2 size={14} />
										</button>
									{/if}
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</div>

	<!-- Volumes Table -->
	<div class="space-y-3">
		<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--text-muted);">
			Volumes ({panelStore.docker.volumes.length})
		</h4>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Docker volumes" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Volume Name</th>
						<th>Driver</th>
						<th>Size</th>
						<th>Status</th>
						<th class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.docker.volumes as vol (vol.name)}
						<tr>
							<th scope="row" class="font-mono text-xs">{vol.name}</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{vol.driver}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{vol.sizeMb} MB</td>
							<td>
								<Badge tone={vol.inUse ? 'ok' : 'warn'}>{vol.inUse ? 'Mounted' : 'Orphaned'}</Badge>
							</td>
							<td>
								<div class="flex justify-end">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										disabled={vol.inUse}
										aria-label="Delete volume {vol.name}"
										onclick={() => void handleDeleteVolume(vol.name)}
									>
										<Trash2 size={14} />
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</div>
</div>

<!-- Native <dialog> Modal: Pull Docker Image -->
<Modal
	open={pullOpen}
	title="Pull Docker Image"
	subtitle="Downloads an OCI image directly via /var/run/docker.sock (pin explicit tags recommended)."
	onclose={() => (pullOpen = false)}
>
	<form id="pull-docker-image-form" onsubmit={handlePullImage} class="space-y-3 text-xs">
		<label class="block space-y-1.5 font-medium">
			<span>Image Reference</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={pullImageRef}
				placeholder="redis:7.4-alpine"
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (pullOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="pull-docker-image-form" class="vp-btn vp-btn-primary" disabled={pulling}>
			<Download size={14} />
			{pulling ? 'Pulling…' : 'Pull Image'}
		</button>
	{/snippet}
</Modal>

<!-- Native <dialog> Modal: Image CVE & Supply-Chain Report -->
<Modal
	open={inspectingImage !== null}
	title={inspectingImage ? `Image Audit — ${inspectingImage.repository}:${inspectingImage.tag}` : 'Image Audit'}
	subtitle={inspectingImage?.scan
		? `Trivy scan • ${inspectingImage.scan.scannedAt} • ${inspectingImage.sizeMb} MB`
		: 'Not scanned yet'}
	size="lg"
	onclose={() => (inspectingImageId = null)}
>
	{#if inspectingImage?.scan}
		<div class="space-y-4">
			<!-- Supply Chain Checks -->
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Container User</p>
					<p
						class="mt-0.5 font-mono text-xs font-semibold"
						style="color: {inspectingImage.scan.runsAsRoot ? 'var(--warn)' : 'var(--ok)'};"
					>
						{inspectingImage.scan.runsAsRoot ? 'USER root (Risk)' : 'Non-root UID'}
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Leaked Secrets</p>
					<p
						class="mt-0.5 font-mono text-xs font-semibold"
						style="color: {inspectingImage.scan.leakedSecrets > 0 ? 'var(--danger)' : 'var(--ok)'};"
					>
						{inspectingImage.scan.leakedSecrets} found
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Tag Pinning</p>
					<p
						class="mt-0.5 font-mono text-xs font-semibold"
						style="color: {inspectingImage.scan.usesLatestTag ? 'var(--warn)' : 'var(--ok)'};"
					>
						{inspectingImage.scan.usesLatestTag ? 'Mutable :latest' : 'Pinned Tag'}
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Image Signature</p>
					<p
						class="mt-0.5 font-mono text-xs font-semibold"
						style="color: {inspectingImage.scan.signedCosign ? 'var(--ok)' : 'var(--warn)'};"
					>
						{inspectingImage.scan.signedCosign ? 'Cosign Verified' : 'Unsigned'}
					</p>
				</div>
			</div>

			<!-- CVE List -->
			{#if inspectingImage.scan.cves.length === 0}
				<div class="vp-card-subtle flex items-center gap-2.5 p-4 text-xs">
					<CheckCircle2 size={16} style="color: var(--ok);" />
					<span>Zero Critical or High vulnerabilities found in OS layers or app packages.</span>
				</div>
			{:else}
				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<div tabindex="0" role="region" aria-label="Image CVEs" class="vp-table-wrapper">
					<table class="vp-table">
						<thead>
							<tr>
								<th>CVE ID</th>
								<th>Severity</th>
								<th>Package</th>
								<th>Installed → Fixed</th>
							</tr>
						</thead>
						<tbody>
							{#each inspectingImage.scan.cves as cve (cve.id)}
								<tr>
									<th scope="row">
										<div class="font-mono text-xs font-semibold">{cve.id}</div>
										<div class="mt-0.5 text-[11px] font-normal" style="color: var(--text-secondary);">
											{cve.title}
										</div>
									</th>
									<td>
										<Badge
											tone={cve.severity === 'critical'
												? 'danger'
												: cve.severity === 'high'
													? 'warn'
													: 'neutral'}
										>
											{cve.severity.toUpperCase()}
										</Badge>
									</td>
									<td class="font-mono text-xs">{cve.pkg}</td>
									<td class="font-mono text-xs">
										<span style="color: var(--text-muted);">{cve.installedVersion}</span>
										<span> → </span>
										<span style="color: var(--ok);">{cve.fixedVersion}</span>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (inspectingImageId = null)}>
			Close
		</button>
		{#if inspectingImage}
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => panelStore.scanDockerImages(inspectingImage.id)}
			>
				<RefreshCw size={14} />
				Re-Scan Image
			</button>
			{#if inspectingImage.scan?.recommendedTag}
				<button
					type="button"
					class="vp-btn vp-btn-primary"
					onclick={() => {
						const id = inspectingImage.id;
						inspectingImageId = null;
						panelStore.patchDockerImage(id);
					}}
				>
					<ArrowUpCircle size={14} />
					Pull Patched Tag (:{inspectingImage.scan.recommendedTag})
				</button>
			{/if}
		{/if}
	{/snippet}
</Modal>
