<script lang="ts">
	import type { DeployWebhook } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Copy,
		FileCode2,
		KeyRound,
		Play,
		Plus,
		Power,
		RefreshCw,
		ShieldCheck,
		Trash2,
		Zap
	} from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let source = $state<DeployWebhook['source']>('github');
	let targetType = $state<DeployWebhook['targetType']>('docker');
	let targetName = $state('');
	let branch = $state('main');
	let createdSecret = $state<string | null>(null);

	let snippetWebhook = $state<DeployWebhook | null>(null);
	let deliveriesWebhookId = $state<string | null>(null);
	const deliveriesWebhook = $derived<DeployWebhook | null>(
		deliveriesWebhookId
			? panelStore.deployWebhooks.find((w) => w.id === deliveriesWebhookId) ?? null
			: null
	);

	function fullUrl(wh: DeployWebhook): string {
		if (panelStore.backendMode === 'live' && typeof window !== 'undefined') {
			return `${window.location.origin}${wh.endpointPath}`;
		}
		return `https://${panelStore.system.hostname}:${panelStore.settings.panelPort}${wh.endpointPath}`;
	}

	function githubActionsYaml(wh: DeployWebhook): string {
		return `# .github/workflows/vpanel-deploy.yml
name: Deploy to vPanel
on:
  push:
    branches: ["${wh.branch}"]

jobs:
  deploy:
    runs-on: ubuntu-latest
    steps:
      - name: Trigger signed vPanel Deploy Webhook
        env:
          VPANEL_WEBHOOK_URL: "${fullUrl(wh)}"
          VPANEL_WEBHOOK_SECRET: \${{ secrets.VPANEL_WEBHOOK_SECRET }}
        run: |
          BODY='{"branch":"${wh.branch}","commit":"'"$GITHUB_SHA"'"}'
          SIG="sha256=$(printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$VPANEL_WEBHOOK_SECRET" | awk '{print $2}')"
          curl -fsSL -X POST "$VPANEL_WEBHOOK_URL" \\
            -H "Content-Type: application/json" \\
            -H "X-Hub-Signature-256: $SIG" \\
            -d "$BODY"`;
	}

	async function copyText(text: string, label: string) {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// headless fallback
		}
		toastStore.push(`${label} copied to clipboard`, { tone: 'ok' });
	}

	async function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		const res = await panelStore.createDeployWebhook({
			name,
			source,
			targetType,
			targetName,
			branch
		});
		if (res) {
			createdSecret = res.secret;
			name = '';
			targetName = '';
		}
	}

	async function handleRotate(id: string) {
		const newSecret = await panelStore.rotateDeployWebhookSecret(id);
		if (newSecret) {
			createdSecret = newSecret;
			addOpen = true;
		}
	}
</script>

<div class="space-y-5">
	<section class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Zap size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Inbound Deploy Webhooks (GitHub Actions / GitLab / Gitea)</h3>
				<Badge tone="ok" dot>HMAC-SHA256</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Auto-deploy Docker containers, PHP/WordPress sites, or custom scripts whenever CI/CD pushes to your target branch. Every request is cryptographically verified via <code class="font-mono">X-Hub-Signature-256</code>.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary shrink-0"
			onclick={() => {
				createdSecret = null;
				addOpen = true;
			}}
		>
			<Plus size={14} />
			Create Deploy Webhook
		</button>
	</section>

	<div class="space-y-3">
		{#each panelStore.deployWebhooks as wh (wh.id)}
			<article class="vp-card p-4 space-y-3">
				<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-start">
					<div class="space-y-1.5 min-w-0">
						<div class="flex flex-wrap items-center gap-2">
							<span class="text-sm font-semibold">{wh.name}</span>
							<Badge tone="accent">{wh.source.toUpperCase()}</Badge>
							<Badge tone="neutral">{wh.targetType}: {wh.targetName}</Badge>
							<Badge tone={wh.enabled ? 'ok' : 'neutral'} dot>
								{wh.enabled ? 'Listening' : 'Paused'}
							</Badge>
						</div>
						<div class="flex items-center gap-2 font-mono text-[11px]" style="color: var(--text-secondary);">
							<span class="truncate">{fullUrl(wh)}</span>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1 shrink-0"
								aria-label={`Copy URL for ${wh.name}`}
								onclick={() => void copyText(fullUrl(wh), 'Webhook URL')}
							>
								<Copy size={12} />
							</button>
						</div>
						<div class="flex flex-wrap items-center gap-3 font-mono text-[11px]" style="color: var(--text-muted);">
							<span>Branch: {wh.branch}</span>
							<span class="inline-flex items-center gap-1" style="color: var(--ok);">
								<ShieldCheck size={11} /> Secret: {wh.secretPrefix}
							</span>
							<span>Last trigger: {wh.lastTriggered}</span>
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-1.5 shrink-0">
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
							onclick={() => (snippetWebhook = wh)}
						>
							<FileCode2 size={12} />
							GitHub YAML
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
							onclick={() => (deliveriesWebhookId = wh.id)}
						>
							Deliveries ({wh.deliveries.length})
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
							onclick={() => panelStore.triggerDeployWebhookTest(wh.id)}
						>
							<Play size={12} />
							Test Deploy
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							title="Rotate HMAC Secret"
							aria-label={`Rotate secret for ${wh.name}`}
							onclick={() => void handleRotate(wh.id)}
						>
							<RefreshCw size={13} />
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							aria-label={`Toggle ${wh.name}`}
							onclick={() => panelStore.toggleDeployWebhook(wh.id)}
						>
							<Power size={13} />
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							style="color: var(--danger);"
							aria-label={`Delete ${wh.name}`}
							onclick={async () => {
								const ok = await confirmStore.ask({
									title: 'Delete Deploy Webhook?',
									description:
										'Permanently invalidates this inbound webhook URL and its HMAC signing secret.',
									target: `${wh.name} (${wh.targetName})`,
									confirmLabel: 'Delete Webhook'
								});
								if (ok) panelStore.removeDeployWebhook(wh.id);
							}}
						>
							<Trash2 size={13} />
						</button>
					</div>
				</div>
			</article>
		{/each}
	</div>
</div>

<!-- Create Webhook Modal -->
<Modal
	open={addOpen}
	title="Create Inbound Deploy Webhook"
	subtitle="Generates a signed HTTPS endpoint for GitHub Actions, GitLab CI, Gitea, or custom pipelines."
	onclose={() => {
		addOpen = false;
		createdSecret = null;
	}}
>
	{#if createdSecret}
		<div class="space-y-3">
			<div class="rounded-xl p-4 space-y-2" style="background: var(--ok-soft);">
				<p class="text-xs font-semibold flex items-center gap-1.5" style="color: var(--ok);">
					<KeyRound size={14} />
					Save your HMAC Signing Secret now (shown once)
				</p>
				<div class="flex items-center gap-2">
					<input type="text" readonly class="vp-input flex-1 font-mono text-xs" value={createdSecret} />
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() => void copyText(createdSecret ?? '', 'HMAC Secret')}
					>
						<Copy size={13} />
						Copy
					</button>
				</div>
			</div>
		</div>
	{:else}
		<form id="add-deploy-wh-form" class="space-y-4" onsubmit={handleCreate}>
			<div class="grid gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>Webhook Name</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						placeholder="GitHub Actions — Storefront"
						class="vp-input w-full"
						bind:value={name}
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>CI / Git Source</span>
					<select class="vp-input w-full" bind:value={source}>
						<option value="github">GitHub / GitHub Actions</option>
						<option value="gitlab">GitLab CI</option>
						<option value="gitea">Gitea / Forgejo</option>
						<option value="custom">Custom CI / Curl</option>
					</select>
				</label>
			</div>

			<div class="grid gap-3 sm:grid-cols-3">
				<label class="block space-y-1 text-xs font-medium">
					<span>Target Type</span>
					<select class="vp-input w-full" bind:value={targetType}>
						<option value="docker">Docker Container/Stack</option>
						<option value="php-wordpress">PHP / WordPress Site</option>
						<option value="nginx">Nginx Static Site</option>
						<option value="script">Custom Deploy Script</option>
					</select>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Target App / Site</span>
					<input
						type="text"
						required
						placeholder="api-gateway"
						class="vp-input w-full font-mono"
						bind:value={targetName}
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Allowed Branch</span>
					<input type="text" required class="vp-input w-full font-mono" bind:value={branch} />
				</label>
			</div>
		</form>
	{/if}

	{#snippet footer()}
		{#if createdSecret}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => {
					addOpen = false;
					createdSecret = null;
				}}
			>
				Done
			</button>
		{:else}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
				Cancel
			</button>
			<button type="submit" form="add-deploy-wh-form" class="vp-btn vp-btn-primary">
				<Plus size={14} />
				Create Webhook
			</button>
		{/if}
	{/snippet}
</Modal>

<!-- GitHub Actions YAML Snippet Modal -->
<Modal
	open={snippetWebhook !== null}
	title={snippetWebhook ? `GitHub Actions Workflow — ${snippetWebhook.name}` : 'GitHub Actions'}
	subtitle="Copy directly into .github/workflows/vpanel-deploy.yml and add VPANEL_WEBHOOK_SECRET to repository secrets."
	size="lg"
	onclose={() => (snippetWebhook = null)}
>
	{#if snippetWebhook}
		<pre
			class="overflow-x-auto rounded-lg border p-4 font-mono text-xs leading-relaxed"
			style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
		>{githubActionsYaml(snippetWebhook)}</pre>
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (snippetWebhook = null)}>
			Close
		</button>
		{#if snippetWebhook}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => void copyText(githubActionsYaml(snippetWebhook!), 'GitHub Actions YAML')}
			>
				<Copy size={13} />
				Copy YAML
			</button>
		{/if}
	{/snippet}
</Modal>

<!-- Delivery History Modal -->
<Modal
	open={deliveriesWebhook !== null}
	title={deliveriesWebhook ? `Delivery History — ${deliveriesWebhook.name}` : 'Delivery History'}
	subtitle="Recent incoming webhook requests, HMAC verification results, and deployment outcomes."
	size="lg"
	onclose={() => (deliveriesWebhookId = null)}
>
	{#if deliveriesWebhook}
		{#if deliveriesWebhook.deliveries.length === 0}
			<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
				No webhook deliveries yet. Click <strong>Test Deploy</strong> to dispatch a signed payload.
			</p>
		{:else}
			<div class="space-y-2.5">
				{#each deliveriesWebhook.deliveries as del (del.id)}
					<div
						class="rounded-xl border p-3.5 text-xs space-y-1.5"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					>
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div class="flex items-center gap-2">
								<Badge tone={del.httpStatus === 200 ? 'ok' : 'danger'} dot>
									HTTP {del.httpStatus}
								</Badge>
								<span class="font-mono font-semibold">{del.source}</span>
								<span class="font-mono text-[11px]" style="color: var(--text-muted);">
									{del.branch}@{del.commitSha}
								</span>
							</div>
							<span class="font-mono text-[11px]" style="color: var(--text-muted);">
								{del.timestamp} · {del.durationMs}ms
							</span>
						</div>
						<p class="font-mono text-[11px]" style="color: var(--text-secondary);">{del.message}</p>
					</div>
				{/each}
			</div>
		{/if}
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (deliveriesWebhookId = null)}>
			Close
		</button>
	{/snippet}
</Modal>
