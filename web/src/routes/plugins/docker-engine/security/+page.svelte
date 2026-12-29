<script lang="ts">
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save, Shield } from '@lucide/svelte';

	let liveRestore = $state(panelStore.docker.security.liveRestore);
	let blockPrivileged = $state(panelStore.docker.security.blockPrivileged);
	let iccDisabled = $state(panelStore.docker.security.iccDisabled);
	let noNewPrivilegesDefault = $state(panelStore.docker.security.noNewPrivilegesDefault);
	let logMaxSizeMb = $state(panelStore.docker.security.logMaxSizeMb);
	let logMaxFiles = $state(panelStore.docker.security.logMaxFiles);

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateDockerSecurity({
			liveRestore,
			blockPrivileged,
			iccDisabled,
			noNewPrivilegesDefault,
			logMaxSizeMb: Number(logMaxSizeMb) || 10,
			logMaxFiles: Number(logMaxFiles) || 3
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
	<div class="flex items-center gap-2">
		<Shield size={16} style="color: var(--ok);" />
		<div>
			<h3 class="text-sm font-semibold">Docker Daemon Hardening (`daemon.json`)</h3>
			<p class="text-xs" style="color: var(--text-secondary);">
				CIS Docker Benchmark defaults protect your VPS from container escape and runaway log growth.
			</p>
		</div>
	</div>

	<div class="space-y-3 text-xs">
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={noNewPrivilegesDefault} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Enforce `no-new-privileges` by Default</strong>
				<span style="color: var(--text-secondary);">Prevents processes inside containers from escalating privileges via setuid binaries.</span>
			</span>
		</label>
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={blockPrivileged} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Block `--privileged` Containers</strong>
				<span style="color: var(--text-secondary);">Prevents full host kernel/device access from container deployments.</span>
			</span>
		</label>
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={iccDisabled} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Restrict Inter-Container Communication (`icc: false`)</strong>
				<span style="color: var(--text-secondary);">Containers only talk over explicit user-defined bridge networks.</span>
			</span>
		</label>
		<label class="flex items-start gap-2.5">
			<input type="checkbox" bind:checked={liveRestore} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Enable Live Restore</strong>
				<span style="color: var(--text-secondary);">Keeps running containers alive during Docker daemon upgrades or restarts.</span>
			</span>
		</label>
	</div>

	<div class="grid grid-cols-1 gap-4 border-t pt-4 sm:grid-cols-2" style="border-color: var(--border-subtle);">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Max Log File Size per Container (MB)</span>
			<input type="number" min="1" max="500" bind:value={logMaxSizeMb} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Max Rotated Log Files</span>
			<input type="number" min="1" max="20" bind:value={logMaxFiles} class="vp-input w-full font-mono" />
		</label>
	</div>

	<div class="flex justify-end">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			Save Daemon Hardening
		</button>
	</div>
</form>
