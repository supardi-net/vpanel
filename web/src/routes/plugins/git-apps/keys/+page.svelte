<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { gitAppsStore } from '#lib/stores/gitApps.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, KeyRound, RotateCw } from '@lucide/svelte';

	let rotating = $state(false);

	async function copyKey() {
		try {
			await navigator.clipboard.writeText(gitAppsStore.state.deployKey.publicKey);
		} catch {
			// ignore headless
		}
		toastStore.push('Ed25519 SSH Deploy Public Key copied', { tone: 'ok' });
	}

	async function handleRotate() {
		const ok = await confirmStore.ask({
			title: 'Regenerate Ed25519 SSH Deploy Key?',
			description: 'Existing private repositories using the old deploy key will need the new public key added in GitHub/GitLab.',
			target: gitAppsStore.state.deployKey.keyPath,
			confirmLabel: 'Hold to Regenerate Key',
			mode: 'hold'
		});
		if (!ok) return;
		rotating = true;
		await gitAppsStore.rotateDeployKey();
		rotating = false;
	}
</script>

<div class="space-y-4">
	<div class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<KeyRound size={16} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Ed25519 SSH Deploy Key (Private Repositories)</h3>
					<Badge tone="ok" dot>chmod 0600</Badge>
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Add this read-only public key under <strong>GitHub → Repo Settings → Deploy keys</strong> or <strong>GitLab → Settings → Repository → Deploy keys</strong> to clone private repos via <code class="font-mono">git@github.com:org/repo.git</code>.
				</p>
			</div>
			<div class="flex items-center gap-2 shrink-0">
				<button type="button" class="vp-btn vp-btn-secondary text-xs" disabled={rotating} onclick={() => void handleRotate()}>
					<RotateCw size={13} class={rotating ? 'animate-spin' : ''} />
					Regenerate
				</button>
				<button type="button" class="vp-btn vp-btn-primary text-xs" onclick={() => void copyKey()}>
					<Copy size={13} />
					Copy Public Key
				</button>
			</div>
		</div>

		<div class="space-y-2 text-xs">
			<p class="font-mono text-[11px]" style="color: var(--text-muted);">
				Fingerprint: {gitAppsStore.state.deployKey.fingerprint}
			</p>
			<pre
				class="overflow-x-auto rounded-lg border p-3.5 font-mono text-xs break-all whitespace-pre-wrap"
				style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
			>{gitAppsStore.state.deployKey.publicKey}</pre>
		</div>
	</div>
</div>
