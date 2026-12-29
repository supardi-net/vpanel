import { panelStore } from '#lib/stores/panel.svelte';

/**
 * Facade API client untuk vPanel.
 * Phase 1 (saat ini): Mengarah ke mock reactive store (localStorage).
 * Phase 2 (Rust backend): Cukup ganti implementasi method di bawah dengan fetch('/api/v1/...') & WebSocket.
 */
export const vpanelApi = {
	mode: 'mock' as const,
	store: panelStore,
	plugins: {
		install: (id: string) => panelStore.installPlugin(id),
		update: (id: string) => panelStore.updatePlugin(id),
		toggle: (id: string) => panelStore.togglePluginEnabled(id),
		uninstall: (id: string) => panelStore.uninstallPlugin(id)
	},
	services: {
		control: (name: string, action: 'start' | 'stop' | 'restart' | 'toggleBoot') =>
			panelStore.controlService(name, action)
	},
	resetDemo: () => panelStore.resetDemoState()
};
