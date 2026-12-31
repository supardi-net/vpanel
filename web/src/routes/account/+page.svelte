<script lang="ts">
	import {
		deleteLiveAdminPasskey,
		fetchLiveAdminPasskeys,
		finishLivePasskeyRegister,
		startLivePasskeyRegister,
		type LiveAdminPasskey
	} from '#lib/api/client';
	import { createPasskeyCredential, isWebAuthnSupported } from '#lib/api/webauthn';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		CheckCircle2,
		Copy,
		Fingerprint,
		LogOut,
		Plus,
		QrCode,
		ShieldCheck,
		Trash2
	} from '@lucide/svelte';
	import QRCode from 'qrcode';

	const currentUser = $derived(
		panelStore.users.find((u) => u.role === 'owner') ??
			panelStore.users[0] ?? {
				id: 'usr-admin',
				username: 'admin',
				fullName: 'Administrator',
				email: 'admin@localhost',
				role: 'owner' as const,
				shell: '/bin/bash',
				sudo: true,
				status: 'active' as const,
				lastLogin: 'Now',
				twoFactorEnabled: panelStore.liveTotpEnabled,
				passkeyCount: 0
			}
	);

	// Passkeys
	let livePasskeys = $state<LiveAdminPasskey[]>([]);
	let newPasskeyName = $state('');
	let registeringPasskey = $state(false);

	// 2FA TOTP
	let totpModalOpen = $state(false);
	let totpSecret = $state('');
	let totpQrSvg = $state('');
	let totpCode = $state('');
	let totpVerifying = $state(false);
	let totpVerified = $state(false);
	let totpVerifyMessage = $state('');
	let totpVerifyOk = $state(false);
	let totpBusy = $state(false);

	async function loadPasskeys() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		livePasskeys = await fetchLiveAdminPasskeys(panelStore.liveApiBase);
	}

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			void loadPasskeys();
		}
	});

	async function handleRegisterPasskey(e: SubmitEvent) {
		e.preventDefault();
		const label = newPasskeyName.trim() || 'Passkey';
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) {
			livePasskeys = [
				{
					id: `pk-demo-${Date.now()}`,
					username: currentUser.username,
					name: label,
					rpId: typeof window !== 'undefined' ? window.location.hostname : 'localhost',
					createdAt: new Date().toISOString().slice(0, 19).replace('T', ' ') + ' UTC',
					lastUsedAt: null
				},
				...livePasskeys
			];
			newPasskeyName = '';
			toastStore.push(`Passkey "${label}" added`, { tone: 'ok' });
			return;
		}
		if (!isWebAuthnSupported()) {
			toastStore.push('Passkeys require HTTPS and a supported browser', { tone: 'warn' });
			return;
		}
		registeringPasskey = true;
		try {
			const start = await startLivePasskeyRegister(panelStore.liveApiBase, label);
			if (!start.ok || !start.challengeId || !start.options) {
				toastStore.push(start.message ?? 'Could not start passkey registration', { tone: 'danger' });
				return;
			}
			const credential = await createPasskeyCredential(start.options);
			const finish = await finishLivePasskeyRegister(
				panelStore.liveApiBase,
				start.challengeId,
				credential
			);
			if (!finish.ok) {
				toastStore.push(finish.message, { tone: 'danger' });
				return;
			}
			newPasskeyName = '';
			toastStore.push(finish.message, { tone: 'ok' });
			await loadPasskeys();
		} catch (err) {
			toastStore.push(err instanceof Error ? err.message : 'Passkey registration cancelled', {
				tone: 'warn'
			});
		} finally {
			registeringPasskey = false;
		}
	}

	async function handleDeletePasskey(pk: LiveAdminPasskey) {
		const ok = await confirmStore.ask({
			title: `Remove passkey "${pk.name}"?`,
			description: 'This device or security key will no longer be able to sign in.',
			confirmLabel: 'Remove',
			tone: 'danger'
		});
		if (!ok) return;
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) {
			livePasskeys = livePasskeys.filter((item) => item.id !== pk.id);
			toastStore.push('Passkey removed', { tone: 'ok' });
			return;
		}
		const res = await deleteLiveAdminPasskey(panelStore.liveApiBase, pk.id);
		toastStore.push(res.message, { tone: res.ok ? 'ok' : 'danger' });
		if (res.ok) await loadPasskeys();
	}

	async function handleToggle2FA() {
		if (totpBusy) return;
		if (currentUser.twoFactorEnabled) {
			const ok = await confirmStore.ask({
				title: 'Disable Two-Factor Authentication?',
				description: 'Removes the TOTP authenticator from your account.',
				confirmLabel: 'Disable 2FA',
				tone: 'danger'
			});
			if (!ok) return;
			totpBusy = true;
			try {
				await panelStore.toggleUser2FA(currentUser.id);
			} finally {
				totpBusy = false;
			}
			return;
		}

		totpBusy = true;
		try {
			const res = await panelStore.toggleUser2FA(currentUser.id);
			if (res.ok && res.otpauthUri) {
				totpSecret = res.totpSecret ?? '';
				totpCode = '';
				totpVerified = false;
				totpVerifyMessage = '';
				totpVerifyOk = false;
				totpQrSvg = await QRCode.toString(res.otpauthUri, {
					type: 'svg',
					margin: 2,
					width: 220,
					errorCorrectionLevel: 'M'
				});
				totpModalOpen = true;
			}
		} finally {
			totpBusy = false;
		}
	}

	async function handleVerifyTotp(e: SubmitEvent) {
		e.preventDefault();
		if (!totpCode.trim()) return;
		totpVerifying = true;
		totpVerifyMessage = '';
		try {
			const res = await panelStore.verifyUser2FA(currentUser.id, totpCode.trim());
			totpVerifyOk = res.ok;
			totpVerifyMessage = res.message;
			if (res.ok) {
				totpVerified = true;
			}
		} finally {
			totpVerifying = false;
		}
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

<div class="mx-auto max-w-4xl space-y-6">
	<!-- Profile Summary -->
	<section class="vp-card p-5">
		<div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
			<div class="flex items-center gap-3.5">
				<div
					class="flex size-12 shrink-0 items-center justify-center rounded-full font-mono text-lg font-bold uppercase"
					style="background: var(--accent-soft); color: var(--accent);"
				>
					{currentUser.username.slice(0, 1)}
				</div>
				<div>
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-base font-semibold font-mono">{currentUser.username}</h2>
						<Badge tone="accent">{currentUser.role}</Badge>
						{#if currentUser.sudo}
							<Badge tone="warn">sudo</Badge>
						{/if}
					</div>
					<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
						{currentUser.fullName}{currentUser.email ? ` · ${currentUser.email}` : ''}
					</p>
				</div>
			</div>
			<div class="text-xs sm:text-right" style="color: var(--text-muted);">
				<p>Last login: <span class="font-mono">{currentUser.lastLogin}</span></p>
				<p class="mt-0.5">Shell: <span class="font-mono">{currentUser.shell}</span></p>
			</div>
		</div>
	</section>

	<!-- Passkeys -->
	<section class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h3 class="text-sm font-semibold flex items-center gap-2">
					<Fingerprint size={15} style="color: var(--accent);" />
					Passkeys
				</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Sign in without a password using Touch ID, Face ID, Windows Hello, or a security key.
				</p>
			</div>
			<form class="flex flex-wrap items-center gap-2" onsubmit={handleRegisterPasskey}>
				<input
					type="text"
					placeholder="Device name (optional)"
					class="vp-input text-xs w-48"
					maxlength="64"
					bind:value={newPasskeyName}
				/>
				<button
					type="submit"
					class="vp-btn vp-btn-primary text-xs"
					disabled={registeringPasskey}
				>
					<Plus size={13} />
					{registeringPasskey ? 'Waiting for sensor…' : 'Add Passkey'}
				</button>
			</form>
		</div>

		{#if livePasskeys.length === 0}
			<p class="text-xs" style="color: var(--text-muted);">
				No passkeys registered yet. Add one above to enable Passkey sign-in on the login screen.
			</p>
		{:else}
			<div class="divide-y rounded-xl border" style="border-color: var(--border-subtle);">
				{#each livePasskeys as pk (pk.id)}
					<div class="flex items-center justify-between gap-3 px-4 py-3 text-xs">
						<div class="min-w-0">
							<p class="font-medium flex items-center gap-2">
								<Fingerprint size={13} style="color: var(--ok);" />
								<span>{pk.name}</span>
							</p>
							<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
								{pk.username} · Added {pk.createdAt}{pk.lastUsedAt ? ` · Last used ${pk.lastUsedAt}` : ''}
							</p>
						</div>
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							style="color: var(--danger);"
							aria-label="Remove passkey {pk.name}"
							onclick={() => void handleDeletePasskey(pk)}
						>
							<Trash2 size={14} />
						</button>
					</div>
				{/each}
			</div>
		{/if}
	</section>

	<!-- Two-Factor Authentication (2FA) -->
	<section class="vp-card p-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<ShieldCheck size={15} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Two-Factor Authentication (2FA)</h3>
					{#if currentUser.twoFactorEnabled}
						<Badge tone="ok" dot>Enabled</Badge>
					{:else}
						<Badge tone="neutral">Not enabled</Badge>
					{/if}
				</div>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Protect your account with a 6-digit code from an authenticator app (Google Authenticator, 1Password, Authy).
				</p>
			</div>
			<button
				type="button"
				class={currentUser.twoFactorEnabled ? 'vp-btn vp-btn-secondary text-xs' : 'vp-btn vp-btn-primary text-xs'}
				disabled={totpBusy}
				onclick={() => void handleToggle2FA()}
			>
				{#if currentUser.twoFactorEnabled}
					Disable 2FA
				{:else}
					<QrCode size={13} />
					{totpBusy ? 'Generating…' : 'Set up 2FA'}
				{/if}
			</button>
		</div>
	</section>

	<!-- Active Sessions -->
	<section class="vp-card p-5 space-y-3">
		<div>
			<h3 class="text-sm font-semibold">Active Sessions</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Browsers and devices currently signed in to your panel account.
			</p>
		</div>

		{#if panelStore.sessions.length === 0}
			<p class="text-xs" style="color: var(--text-muted);">No active sessions recorded.</p>
		{:else}
			<div class="divide-y rounded-xl border" style="border-color: var(--border-subtle);">
				{#each panelStore.sessions as sess (sess.id)}
					<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-xs">
						<div class="min-w-0">
							<p class="font-medium flex items-center gap-2">
								<span>{sess.device}</span>
								{#if sess.current}
									<Badge tone="ok">Current</Badge>
								{/if}
							</p>
							<p class="mt-0.5 text-[11px] font-mono" style="color: var(--text-muted);">
								{sess.ip}{sess.location ? ` · ${sess.location}` : ''} · Active {sess.lastActive}
							</p>
						</div>
						{#if !sess.current}
							<button
								type="button"
								class="vp-btn vp-btn-ghost px-2.5 py-1 text-xs"
								style="color: var(--danger);"
								onclick={() => panelStore.revokeSession(sess.id)}
							>
								<LogOut size={13} />
								Revoke
							</button>
						{/if}
					</div>
				{/each}
			</div>
		{/if}
	</section>
</div>

<!-- 2FA TOTP Pairing Modal -->
<Modal
	open={totpModalOpen}
	title="Set up Two-Factor Authentication"
	subtitle="Scan this QR code with your authenticator app and enter the 6-digit code to activate."
	onclose={() => (totpModalOpen = false)}
>
	<div class="space-y-4">
		<div class="flex flex-col items-center gap-3 rounded-xl border p-4" style="background: #ffffff; border-color: var(--border-subtle);">
			<!-- eslint-disable-next-line svelte/no-at-html-tags -->
			{@html totpQrSvg}
		</div>

		{#if totpSecret}
			<div class="space-y-1 text-xs">
				<span class="font-medium" style="color: var(--text-secondary);">Manual Setup Key</span>
				<div class="flex items-center gap-2">
					<code class="vp-input flex-1 font-mono text-xs select-all">{totpSecret}</code>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() => void copyText(totpSecret, 'Setup key')}
					>
						<Copy size={12} />
						Copy
					</button>
				</div>
			</div>
		{/if}

		<form class="space-y-3" onsubmit={handleVerifyTotp}>
			<label class="block space-y-1 text-xs font-medium">
				<span>6-Digit Verification Code</span>
				<input
					type="text"
					inputmode="numeric"
					maxlength="6"
					placeholder="000000"
					class="vp-input w-full text-center font-mono text-base tracking-[0.3em]"
					required
					bind:value={totpCode}
				/>
			</label>
			{#if totpVerifyMessage}
				<p class="text-xs flex items-center gap-1.5" style="color: {totpVerifyOk ? 'var(--ok)' : 'var(--danger)'};">
					{#if totpVerifyOk}
						<CheckCircle2 size={13} />
					{/if}
					{totpVerifyMessage}
				</p>
			{/if}
			<div class="flex justify-end gap-2">
				<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => (totpModalOpen = false)}>
					{totpVerified ? 'Done' : 'Cancel'}
				</button>
				{#if !totpVerified}
					<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={totpVerifying}>
						{totpVerifying ? 'Verifying…' : 'Verify & Activate'}
					</button>
				{/if}
			</div>
		</form>
	</div>
</Modal>
