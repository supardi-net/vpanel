<script lang="ts">
	import { goto } from '$app/navigation';
	import { loginLive } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import BrandLogo from '#lib/components/ui/BrandLogo.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Fingerprint, KeyRound, Lock, ShieldCheck } from '@lucide/svelte';

	let username = $state('');
	let password = $state('');
	let totpCode = $state('');
	let step = $state<'credentials' | 'totp'>('credentials');
	let errorMsg = $state('');
	let submitting = $state(false);

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.authenticated) {
			void goto('/');
		}
	});

	async function handlePasskeyLogin() {
		if (panelStore.backendMode === 'live' && panelStore.authRequired) {
			errorMsg = 'Passkey WebAuthn is not enrolled yet on this server. Sign in with your Argon2id admin password below.';
			return;
		}
		panelStore.recordLoginEvent('passkey', username.trim() || 'supardi');
		await goto('/');
	}

	async function handleCredentials(e: SubmitEvent) {
		e.preventDefault();
		errorMsg = '';
		if (!username.trim() || !password.trim()) {
			errorMsg = 'Username and password are required.';
			return;
		}
		// In Live Rust Daemon mode without TOTP configured, verify Argon2id directly
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null && !panelStore.liveTotpEnabled) {
			submitting = true;
			const res = await loginLive(panelStore.liveApiBase, username.trim(), password);
			submitting = false;
			if (!res.ok) {
				errorMsg = res.message;
				return;
			}
			await panelStore.refreshLiveDataAfterLogin(res.session.username);
			panelStore.recordLoginEvent('password-totp', res.session.username);
			await goto('/');
			return;
		}
		step = 'totp';
	}

	async function handleTotpVerify(e: SubmitEvent) {
		e.preventDefault();
		errorMsg = '';
		const clean = totpCode.replace(/\s+/g, '');
		if (!/^\d{6}$/.test(clean)) {
			errorMsg = 'Enter any 6-digit authenticator code (e.g. 482910) for demo verification.';
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			submitting = true;
			const res = await loginLive(panelStore.liveApiBase, username.trim(), password, clean);
			submitting = false;
			if (!res.ok) {
				errorMsg = res.message;
				return;
			}
			await panelStore.refreshLiveDataAfterLogin(res.session.username);
			panelStore.recordLoginEvent('password-totp', res.session.username);
			await goto('/');
			return;
		}
		panelStore.recordLoginEvent('password-totp', username.trim() || 'supardi');
		await goto('/');
	}
</script>

<div class="flex min-h-dvh items-center justify-center px-4 py-10">
	<div class="w-full max-w-md space-y-5">
		<!-- Brand Header -->
		<div class="text-center space-y-2">
			<div
				class="mx-auto flex size-12 items-center justify-center rounded-2xl border shadow-sm"
				style="background: #0B1324; color: #FFFFFF; border-color: var(--border-strong);"
			>
				<BrandLogo size={34} />
			</div>
			<h1 class="text-xl font-semibold tracking-tight">Sign in to vPanel</h1>
			<p class="text-xs" style="color: var(--text-secondary);">
				Admin Control Plane · <span class="font-mono">{panelStore.system.hostname}:{panelStore.settings.panelPort}</span>
			</p>
		</div>

		<div class="vp-card p-6 space-y-5">
			<!-- Passkey Auth (Active in Mock Demo; Disabled until WebAuthn backend enrollment in Live Mode) -->
			<button
				type="button"
				class={panelStore.backendMode === 'live'
					? 'vp-btn vp-btn-secondary w-full justify-center py-2.5 opacity-60 cursor-not-allowed'
					: 'vp-btn vp-btn-primary w-full justify-center py-2.5'}
				disabled={panelStore.backendMode === 'live'}
				onclick={() => void handlePasskeyLogin()}
			>
				<Fingerprint size={16} />
				{panelStore.backendMode === 'live'
					? 'Passkey / Hardware Key (WebAuthn — Coming Soon)'
					: 'Sign in with Passkey / Hardware Key'}
			</button>

			<div class="relative flex items-center justify-center">
				<div class="w-full border-t" style="border-color: var(--border-subtle);"></div>
				<span
					class="px-3 text-[11px] font-medium whitespace-nowrap"
					style="background: var(--bg-surface); color: var(--text-muted);"
				>
					{panelStore.backendMode === 'live'
						? 'sign in with Argon2id credentials'
						: 'or password + 2FA TOTP'}
				</span>
				<div class="w-full border-t" style="border-color: var(--border-subtle);"></div>
			</div>

			{#if step === 'credentials'}
				<form class="space-y-4" onsubmit={handleCredentials}>
					<div class="space-y-1.5">
						<label for="login-user" class="block text-xs font-medium">Username</label>
						<input
							id="login-user"
							type="text"
							autocomplete="username"
							placeholder="Enter admin username"
							class="vp-input w-full font-mono"
							required
							bind:value={username}
						/>
					</div>
					<div class="space-y-1.5">
						<label for="login-pass" class="block text-xs font-medium">Password</label>
						<input
							id="login-pass"
							type="password"
							autocomplete="current-password"
							placeholder="Enter admin password"
							class="vp-input w-full"
							required
							bind:value={password}
						/>
					</div>
					{#if errorMsg}
						<p class="text-xs" style="color: var(--danger);">{errorMsg}</p>
					{/if}
					<button
						type="submit"
						class={panelStore.backendMode === 'live'
							? 'vp-btn vp-btn-primary w-full justify-center'
							: 'vp-btn vp-btn-secondary w-full justify-center'}
						disabled={submitting}
					>
						<Lock size={14} />
						{submitting
							? 'Verifying Argon2id…'
							: panelStore.backendMode === 'live' && !panelStore.liveTotpEnabled
								? 'Sign in with Argon2id'
								: 'Continue to 2FA Verification'}
					</button>
				</form>
			{:else}
				<form class="space-y-4" onsubmit={handleTotpVerify}>
					<div
						class="rounded-xl border p-3.5 text-xs space-y-1"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					>
						<p class="font-semibold flex items-center gap-1.5">
							<KeyRound size={13} style="color: var(--accent);" />
							Two-Factor Authenticator (TOTP)
						</p>
						<p style="color: var(--text-secondary);">
							Enter the 6-digit code from your authenticator app for <strong class="font-mono">{username}</strong>.
						</p>
					</div>

					<div class="space-y-1.5">
						<label for="login-totp" class="block text-xs font-medium">6-Digit TOTP Code</label>
						<!-- svelte-ignore a11y_autofocus -->
						<input
							id="login-totp"
							type="text"
							inputmode="numeric"
							maxlength="6"
							placeholder="482910"
							class="vp-input w-full text-center font-mono text-lg tracking-[0.35em]"
							autofocus
							required
							bind:value={totpCode}
						/>
					</div>
					{#if errorMsg}
						<p class="text-xs" style="color: var(--danger);">{errorMsg}</p>
					{/if}
					<div class="flex gap-2">
						<button
							type="button"
							class="vp-btn vp-btn-secondary"
							onclick={() => {
								step = 'credentials';
								errorMsg = '';
							}}
						>
							Back
						</button>
						<button type="submit" class="vp-btn vp-btn-primary flex-1 justify-center">
							Verify &amp; Enter Panel
						</button>
					</div>
				</form>
			{/if}
		</div>

		<div class="flex flex-col items-center gap-2 text-[11px]" style="color: var(--text-muted);">
			<div class="flex flex-wrap items-center justify-center gap-2">
				<Badge tone="ok" dot>TLS 1.3</Badge>
				<span class="inline-flex items-center gap-1">
					<ShieldCheck size={12} style="color: var(--ok);" />
					Argon2id + WebAuthn + Rate-Limited
				</span>
			</div>
			<a href="/portal/login" class="hover:underline" style="color: var(--accent);">
				Hosting customer? Sign in to Customer Portal (/portal/login) →
			</a>
		</div>
	</div>
</div>
