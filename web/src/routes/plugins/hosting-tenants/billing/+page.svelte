<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, KeyRound, ShieldCheck } from '@lucide/svelte';

	const endpoint = $derived(
		`https://${panelStore.system.hostname}:${panelStore.settings.panelPort}/api/v1/plugins/hosting-tenants/proxy/provision`
	);

	async function copyEndpoint() {
		try {
			await navigator.clipboard.writeText(endpoint);
		} catch {
			// ignore in headless
		}
		toastStore.push('Provisioning API endpoint copied', { tone: 'ok' });
	}
</script>

<div class="space-y-5">
	<section class="vp-card p-5 space-y-4">
		<div class="flex items-center justify-between gap-2">
			<div class="flex items-center gap-2">
				<KeyRound size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">WHMCS / FOSSBilling / Blesta Provisioning API</h3>
			</div>
			<Badge tone="ok" dot>REST + HMAC-SHA256</Badge>
		</div>
		<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
			Automate account creation, suspension on overdue invoices, package upgrades, and customer SSO directly from WHMCS, Blesta, or FOSSBilling.
		</p>

		<div class="space-y-2">
			<span class="block text-xs font-medium">Provisioning Endpoint</span>
			<div class="flex items-center gap-2">
				<input type="text" readonly class="vp-input flex-1 font-mono text-xs" value={endpoint} />
				<button type="button" class="vp-btn vp-btn-secondary shrink-0 text-xs" onclick={() => void copyEndpoint()}>
					<Copy size={13} />
					Copy
				</button>
			</div>
		</div>

		<div class="vp-card-subtle divide-y font-mono text-xs" style="border-color: var(--border-subtle);">
			<div class="flex justify-between p-3">
				<span style="color: var(--text-muted);">API Key Prefix</span>
				<span>{panelStore.hosting.provisioningApiKeyPrefix}</span>
			</div>
			<div class="flex justify-between p-3">
				<span style="color: var(--text-muted);">Supported Actions</span>
				<span>create · suspend · unsuspend · upgrade · sso · terminate</span>
			</div>
			<div class="flex justify-between p-3">
				<span style="color: var(--text-muted);">Isolation Enforcement</span>
				<span class="inline-flex items-center gap-1" style="color: var(--ok);">
					<ShieldCheck size={12} /> Mandatory cgroups v2 + chroot
				</span>
			</div>
		</div>
	</section>
</div>
