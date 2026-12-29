<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { ExternalLink, KeyRound, Lock, Mail, ShieldCheck } from '@lucide/svelte';

	const activeMailboxes = $derived(
		panelStore.mail.mailboxes.filter((m) => m.status === 'active')
	);
</script>

<div class="space-y-5">
	<!-- Zero-Trust Privacy Lock Banner -->
	<section class="vp-card p-6 space-y-4">
		<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-start">
			<div class="flex items-start gap-3.5">
				<div
					class="flex size-11 shrink-0 items-center justify-center rounded-2xl border"
					style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent); color: var(--ok);"
				>
					<Lock size={20} />
				</div>
				<div class="space-y-1.5">
					<div class="flex flex-wrap items-center gap-2">
						<h3 class="text-base font-semibold">Zero-Trust Mailbox Privacy Lock Active</h3>
						<Badge tone="ok" dot>Dovecot mail_crypt (EC P-256)</Badge>
					</div>
					<p class="max-w-2xl text-xs leading-relaxed" style="color: var(--text-secondary);">
						To protect tenant &amp; employee privacy in multi-tenant hosting, Admin Control Plane sessions
						(<code class="font-mono">:8443</code>) are strictly blocked from reading, sending, or
						browsing private mailbox contents (<code class="font-mono">HTTP 401</code>). Every mailbox
						is encrypted at rest with a personal EC P-256 keypair and can only be unlocked through the
						isolated Standalone Webmail login using the owner’s mailbox password or Recovery Key.
					</p>
				</div>
			</div>

			<a href="/webmail" class="vp-btn vp-btn-primary shrink-0 text-xs">
				<ExternalLink size={14} />
				Open Standalone Webmail
			</a>
		</div>

		<div class="grid gap-3 sm:grid-cols-3 text-xs">
			<div class="vp-card-subtle p-3.5 space-y-1">
				<div class="flex items-center gap-1.5 font-semibold">
					<ShieldCheck size={14} style="color: var(--ok);" />
					Encrypted at Rest
				</div>
				<p style="color: var(--text-secondary);">
					Incoming SMTP &amp; outgoing Sent messages are stored as ciphertext on disk — unreadable via
					File Manager, SSH <code class="font-mono">root</code>, or stolen disk backups.
				</p>
			</div>
			<div class="vp-card-subtle p-3.5 space-y-1">
				<div class="flex items-center gap-1.5 font-semibold">
					<Lock size={14} style="color: var(--accent);" />
					Isolated Cookie &amp; Session
				</div>
				<p style="color: var(--text-secondary);">
					<code class="font-mono">/webmail</code> issues its own scoped
					<code class="font-mono">vpanel_webmail_session</code> cookie (1 mailbox only) and works on
					both <code class="font-mono">:8443/webmail</code> and <code class="font-mono">:2083/webmail</code>.
				</p>
			</div>
			<div class="vp-card-subtle p-3.5 space-y-1">
				<div class="flex items-center gap-1.5 font-semibold">
					<KeyRound size={14} style="color: var(--warn);" />
					120-Bit Recovery Key
				</div>
				<p style="color: var(--text-secondary);">
					Each mailbox owner receives a one-time <code class="font-mono">VPMAIL-...</code> Recovery Key
					at creation to recover forgotten passwords without losing encrypted mail.
				</p>
			</div>
		</div>
	</section>

	<!-- Quick Launch Links (Pre-fills email on /webmail — still requires mailbox password!) -->
	<section class="vp-card p-5 space-y-3">
		<div class="flex items-center justify-between">
			<div>
				<h4 class="text-sm font-semibold">Active Mailboxes ({activeMailboxes.length})</h4>
				<p class="text-xs" style="color: var(--text-secondary);">
					Share or launch the standalone Webmail sign-in link for a specific mailbox (mailbox password required).
				</p>
			</div>
		</div>

		{#if activeMailboxes.length === 0}
			<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
				No active mailboxes provisioned yet. Create one inside a mail domain first.
			</p>
		{:else}
			<div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
				{#each activeMailboxes as mb (mb.id)}
					<div
						class="flex items-center justify-between gap-2 rounded-xl border px-3.5 py-2.5"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<div class="min-w-0">
							<div class="flex items-center gap-1.5">
								<Mail size={13} style="color: var(--accent);" />
								<span class="truncate font-mono text-xs font-semibold">{mb.address}</span>
							</div>
							<span class="font-mono text-[10px]" style="color: var(--text-muted);">
								{mb.usedMb} MB / {mb.quotaGb} GB · Zero-Access
							</span>
						</div>
						<a
							href="/webmail?email={encodeURIComponent(mb.address)}"
							class="vp-btn vp-btn-secondary shrink-0 px-2.5 py-1 text-xs"
						>
							<ExternalLink size={12} />
							Sign In
						</a>
					</div>
				{/each}
			</div>
		{/if}
	</section>
</div>
