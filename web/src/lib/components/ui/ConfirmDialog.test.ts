import { i18n } from '#lib/i18n/index.svelte';
import { confirmStore } from '#lib/stores/confirm.svelte';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ConfirmDialog from './ConfirmDialog.svelte';

describe('ConfirmDialog & HoldToConfirmButton', () => {
	beforeEach(() => {
		i18n.setLocale('en');
		confirmStore.resolve(false);
	});

	afterEach(() => {
		confirmStore.resolve(false);
		vi.restoreAllMocks();
	});

	it('resolves true on click and false on cancel for standard click confirmations', async () => {
		render(ConfirmDialog);

		const p1 = confirmStore.ask({
			title: 'Delete Cron Job?',
			description: 'Stops scheduled execution.',
			target: 'backup-nightly',
			confirmLabel: 'Delete Job'
		});

		expect(await screen.findByText('Delete Cron Job?')).toBeInTheDocument();
		expect(screen.getByText('backup-nightly')).toBeInTheDocument();

		await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
		expect(await p1).toBe(false);

		const p2 = confirmStore.ask({
			title: 'Delete Cron Job?',
			description: 'Stops scheduled execution.',
			confirmLabel: 'Delete Job'
		});

		await fireEvent.click(await screen.findByRole('button', { name: 'Delete Job' }));
		expect(await p2).toBe(true);
	});

	it('blocks quick clicks and confirms only after holding full duration in hold mode', async () => {
		let fakeNow = 1000;
		vi.spyOn(performance, 'now').mockImplementation(() => fakeNow);

		const callbacks: FrameRequestCallback[] = [];
		vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => {
			callbacks.push(cb);
			return callbacks.length;
		});
		vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => {});

		render(ConfirmDialog);

		const pending = confirmStore.ask({
			title: 'Drop PostgreSQL Database?',
			description: 'Permanently drops all tables.',
			target: 'prod_db',
			consequence: 'Cannot be undone.',
			confirmLabel: 'Hold to Drop Database',
			mode: 'hold',
			holdDurationMs: 1200
		});

		const holdBtn = await screen.findByRole('button', { name: /Hold to Drop Database/i });

		// 1. Short tap (100ms) must NOT confirm and must show guidance hint
		await fireEvent.pointerDown(holdBtn, { button: 0, pointerType: 'mouse' });
		fakeNow = 1100;
		await fireEvent.pointerUp(holdBtn);

		expect(confirmStore.active).not.toBeNull();
		expect(screen.getByText(/Released too early/i)).toBeInTheDocument();

		// 2. Full hold (1250ms >= 1200ms) must confirm
		callbacks.length = 0;
		fakeNow = 2000;
		await fireEvent.pointerDown(holdBtn, { button: 0, pointerType: 'mouse' });
		fakeNow = 3250;
		const cb = callbacks.shift();
		expect(cb).toBeDefined();
		cb?.(fakeNow);

		expect(await pending).toBe(true);
		expect(confirmStore.active).toBeNull();
	});

	it('supports keyboard Space hold for accessibility', async () => {
		let fakeNow = 500;
		vi.spyOn(performance, 'now').mockImplementation(() => fakeNow);

		const callbacks: FrameRequestCallback[] = [];
		vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => {
			callbacks.push(cb);
			return callbacks.length;
		});
		vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => {});

		render(ConfirmDialog);

		const pending = confirmStore.ask({
			title: 'Uninstall Plugin?',
			description: 'Removes package.',
			confirmLabel: 'Hold to Uninstall',
			mode: 'hold',
			holdDurationMs: 1000
		});

		const holdBtn = await screen.findByRole('button', { name: /Hold to Uninstall/i });
		await fireEvent.keyDown(holdBtn, { key: ' ' });
		fakeNow = 1600;
		callbacks.shift()?.(fakeNow);

		expect(await pending).toBe(true);
	});
});
