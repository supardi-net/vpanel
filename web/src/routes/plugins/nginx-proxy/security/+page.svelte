<script lang="ts">
	import type { NginxGlobalSecurity } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save, Shield } from '@lucide/svelte';

	let preset = $state<NginxGlobalSecurity['preset']>(panelStore.nginx.globalSecurity.preset);
	let http3Quic = $state(panelStore.nginx.globalSecurity.http3Quic);
	let brotliLevel = $state(panelStore.nginx.globalSecurity.brotliLevel);
	let serverTokensOff = $state(panelStore.nginx.globalSecurity.serverTokensOff);
	let tlsMinVersion = $state<NginxGlobalSecurity['tlsMinVersion']>(
		panelStore.nginx.globalSecurity.tlsMinVersion
	);
	let clientMaxBodyMb = $state(panelStore.nginx.globalSecurity.clientMaxBodyMb);
	let defaultRateLimitRps = $state(panelStore.nginx.globalSecurity.defaultRateLimitRps);

	function applyPreset(next: NginxGlobalSecurity['preset']) {
		preset = next;
		if (next === 'recommended') {
			http3Quic = true;
			brotliLevel = 5;
			serverTokensOff = true;
			tlsMinVersion = '1.2';
			defaultRateLimitRps = 60;
		} else if (next === 'strict-waf') {
			http3Quic = true;
			brotliLevel = 6;
			serverTokensOff = true;
			tlsMinVersion = '1.3';
			defaultRateLimitRps = 30;
		}
	}

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateNginxGlobalSecurity({
			preset,
			http3Quic,
			brotliLevel: Number(brotliLevel) || 5,
			serverTokensOff,
			tlsMinVersion,
			clientMaxBodyMb: Number(clientMaxBodyMb) || 32,
			defaultRateLimitRps: Number(defaultRateLimitRps) || 60
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
	<div class="flex items-center gap-2">
		<Shield size={16} style="color: var(--accent);" />
		<div>
			<h3 class="text-sm font-semibold">Global Nginx Hardening & Performance</h3>
			<p class="text-xs" style="color: var(--text-secondary);">
				Choose a one-click enterprise baseline or customize protocol and compression settings.
			</p>
		</div>
	</div>

	<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
		{#each [
			{
				id: 'recommended',
				title: 'Recommended Hardened',
				desc: 'TLS 1.2/1.3, HTTP/3, Brotli L5, hidden version banner.'
			},
			{
				id: 'strict-waf',
				title: 'Strict Enterprise',
				desc: 'TLS 1.3 only, aggressive 30 req/s rate limit, strict WAF.'
			},
			{
				id: 'custom',
				title: 'Custom',
				desc: 'Fine-tune every Nginx directive individually.'
			}
		] as opt (opt.id)}
			<button
				type="button"
				onclick={() => applyPreset(opt.id as NginxGlobalSecurity['preset'])}
				class="rounded-xl border p-3.5 text-left transition-colors"
				style={preset === opt.id
					? 'background: var(--accent-soft); border-color: var(--accent);'
					: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
			>
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold">{opt.title}</span>
					{#if preset === opt.id}
						<Badge tone="accent">Active</Badge>
					{/if}
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">{opt.desc}</p>
			</button>
		{/each}
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Minimum TLS Version</span>
			<select
				bind:value={tlsMinVersion}
				onchange={() => (preset = 'custom')}
				class="vp-input w-full font-mono"
			>
				<option value="1.2">TLS 1.2 + 1.3</option>
				<option value="1.3">TLS 1.3 Only (Strict)</option>
			</select>
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Max Upload Size (MB)</span>
			<input type="number" min="1" max="2048" bind:value={clientMaxBodyMb} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Default Rate Limit (req/s)</span>
			<input type="number" min="5" max="5000" bind:value={defaultRateLimitRps} class="vp-input w-full font-mono" />
		</label>
	</div>

	<div class="space-y-2.5 border-t pt-4 text-xs" style="border-color: var(--border-subtle);">
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={serverTokensOff} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Hide Nginx Version (`server_tokens off`)</strong>
				<span style="color: var(--text-secondary);">Prevents fingerprinting of exact Nginx build versions.</span>
			</span>
		</label>
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={http3Quic} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Enable HTTP/3 QUIC Globally</strong>
				<span style="color: var(--text-secondary);">Advertises `Alt-Svc: h3=":443"` on TLS-enabled sites.</span>
			</span>
		</label>
	</div>

	<div class="flex justify-end">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			Save Global Security
		</button>
	</div>
</form>
