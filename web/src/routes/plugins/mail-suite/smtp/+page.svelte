<script lang="ts">
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save, ShieldCheck } from '@lucide/svelte';

	let enforceTls13 = $state(panelStore.mail.smtp.enforceTls13);
	let mtaStsEnabled = $state(panelStore.mail.smtp.mtaStsEnabled);
	let postscreenEnabled = $state(panelStore.mail.smtp.postscreenEnabled ?? true);
	let maxMessageSizeMb = $state(panelStore.mail.smtp.maxMessageSizeMb);
	let globalRateLimitPerHour = $state(panelStore.mail.smtp.globalRateLimitPerHour);
	let relayEnabled = $state(panelStore.mail.smtp.relayEnabled);
	let relayHost = $state(panelStore.mail.smtp.relayHost);
	let relayPort = $state(panelStore.mail.smtp.relayPort);
	let relayUsername = $state(panelStore.mail.smtp.relayUsername);

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateMailSmtp({
			enforceTls13,
			mtaStsEnabled,
			postscreenEnabled,
			maxMessageSizeMb: Number(maxMessageSizeMb) || 25,
			globalRateLimitPerHour: Number(globalRateLimitPerHour) || 500,
			relayEnabled,
			relayHost: relayHost.trim(),
			relayPort: Number(relayPort) || 587,
			relayUsername: relayUsername.trim()
		});
	}
</script>

<form onsubmit={handleSave} class="space-y-5">
	<section class="vp-card space-y-4 p-5">
		<div class="flex items-center gap-2">
			<ShieldCheck size={16} style="color: var(--ok);" />
			<div>
				<h3 class="text-sm font-semibold">Transport Security & Protocol Limits</h3>
				<p class="text-xs" style="color: var(--text-secondary);">
					Hardened TLS defaults keep credentials and mail transit encrypted out of the box.
				</p>
			</div>
		</div>

		<div class="space-y-2.5">
			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={enforceTls13} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Require Modern TLS (TLS 1.2 / 1.3) on Port 587 & 993</strong>
					<span style="color: var(--text-secondary);">
						Disables plaintext password authentication and legacy SSLv3/TLS 1.0 ciphers.
					</span>
				</span>
			</label>

			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={mtaStsEnabled} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Enable MTA-STS Policy Enforcement (RFC 8461)</strong>
					<span style="color: var(--text-secondary);">
						Publishes <code class="font-mono">/.well-known/mta-sts.txt</code> over HTTPS to prevent SMTP TLS downgrade attacks.
					</span>
				</span>
			</label>

			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={postscreenEnabled} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Enable Postfix postscreen Anti-Botnet Shield (Port 25)</strong>
					<span style="color: var(--text-secondary);">
						Enforces RFC 5321 pre-greeting, pipelining &amp; bare-newline screening to drop spam zombies before smtpd workers.
					</span>
				</span>
			</label>
		</div>

		<div class="grid grid-cols-1 gap-4 pt-1 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Max Message / Attachment Size (MB)</span>
				<input
					type="number"
					min="5"
					max="100"
					bind:value={maxMessageSizeMb}
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Global Outbound Rate Limit (emails / hour)</span>
				<input
					type="number"
					min="50"
					max="50000"
					bind:value={globalRateLimitPerHour}
					class="vp-input w-full font-mono"
				/>
			</label>
		</div>
	</section>

	<!-- Outbound SMTP Relay / Smarthost -->
	<section class="vp-card space-y-4 p-5">
		<div>
			<h3 class="text-sm font-semibold">Outbound SMTP Relay / Smarthost (Optional)</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Helpful if your VPS provider blocks outbound port 25. Route outgoing mail via Amazon SES,
				Postmark, Mailgun, or Brevo.
			</p>
		</div>

		<label class="flex items-center gap-2.5 text-xs font-medium">
			<input type="checkbox" bind:checked={relayEnabled} class="size-4 accent-indigo-500" />
			<span>Enable External SMTP Relay</span>
		</label>

		{#if relayEnabled}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
				<label class="block space-y-1 text-xs font-medium sm:col-span-2">
					<span>Relay Host</span>
					<input type="text" bind:value={relayHost} class="vp-input w-full font-mono" />
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Port</span>
					<input type="number" bind:value={relayPort} class="vp-input w-full font-mono" />
				</label>
			</div>
			<label class="block space-y-1 text-xs font-medium">
				<span>SMTP Relay Username</span>
				<input
					type="text"
					bind:value={relayUsername}
					placeholder="AKIA..."
					class="vp-input w-full font-mono"
				/>
			</label>
		{/if}

		<div class="flex justify-end pt-2">
			<button type="submit" class="vp-btn vp-btn-primary">
				<Save size={14} />
				Save SMTP & Security Settings
			</button>
		</div>
	</section>
</form>
