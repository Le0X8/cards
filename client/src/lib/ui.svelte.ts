// UI state shared across components: rules panel, tooltips, hints.

import type { Card } from './types';

/** A tooltip line; `kind` adds an icon and color (fits / doesn't fit / warning). */
export type TipLine = string | { text: string; kind: 'ok' | 'no' | 'warn' };
export const ok = (text: string): TipLine => ({ text, kind: 'ok' });
export const no = (text: string): TipLine => ({ text, kind: 'no' });
export const warning = (text: string): TipLine => ({ text, kind: 'warn' });

export type TipContent = { title: string; lines: TipLine[]; card?: Card; section?: string };
export type Tip = TipContent & { x: number; y: number; bottom: number; touch: boolean };

class Ui {
	rulesOpen = $state(false);
	/** Section to scroll to when the rules open. */
	rulesSection = $state<string | null>(null);
	tip = $state<Tip | null>(null);
	hints = $state(localStorage.getItem('cards-hints') !== 'off');

	openRules(section: string | null = null) {
		this.rulesSection = section;
		this.rulesOpen = true;
		this.tip = null;
	}

	toggleHints() {
		this.hints = !this.hints;
		localStorage.setItem('cards-hints', this.hints ? 'on' : 'off');
	}
}

export const ui = new Ui();

const LONG_PRESS_MS = 450;

/**
 * Shows a tooltip while hovering the element (mouse) or after pressing and holding
 * it (touch). Right click opens the rules at the tooltip's section. `get` is called
 * when the tooltip opens, so the content is always current.
 */
export function tip(node: HTMLElement, get: () => TipContent | null) {
	let getter = get;
	let shown = false;
	let timer: ReturnType<typeof setTimeout> | undefined;
	let longPressed = false;
	let start = { x: 0, y: 0 };

	const show = (touch: boolean) => {
		const content = getter();
		if (!content) return;
		const r = node.getBoundingClientRect();
		ui.tip = { ...content, x: r.left + r.width / 2, y: r.top, bottom: r.bottom, touch };
		shown = true;
	};
	const hide = () => {
		if (shown) ui.tip = null;
		shown = false;
	};
	const enter = (e: PointerEvent) => {
		if (e.pointerType === 'mouse') show(false);
	};
	const leaveNode = (e: PointerEvent) => {
		if (e.pointerType === 'mouse') hide();
	};
	const down = (e: PointerEvent) => {
		if (e.pointerType === 'mouse') return;
		clearTimeout(timer);
		longPressed = false;
		start = { x: e.clientX, y: e.clientY };
		timer = setTimeout(() => {
			timer = undefined;
			longPressed = true;
			show(true);
		}, LONG_PRESS_MS);
	};
	const cancel = () => {
		clearTimeout(timer);
		timer = undefined;
	};
	// Scrolling the hand cancels the press, a trembling finger doesn't.
	const move = (e: PointerEvent) => {
		if (timer !== undefined && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 10) cancel();
	};
	// A long press only shows the tooltip, it doesn't also click (select) the element.
	const click = (e: MouseEvent) => {
		if (!longPressed) return;
		longPressed = false;
		e.preventDefault();
		e.stopImmediatePropagation();
	};
	const context = (e: MouseEvent) => {
		// On touch screens a long press fires this too; that's for the tooltip.
		if (longPressed || timer !== undefined) e.preventDefault();
		if (longPressed) return;
		const section = getter()?.section;
		if (!section) return;
		e.preventDefault();
		ui.openRules(section);
	};
	// The next touch anywhere hides a tooltip opened by a long press.
	const outside = (e: PointerEvent) => {
		if (shown && ui.tip?.touch && !node.contains(e.target as Node)) hide();
	};

	node.addEventListener('pointerenter', enter);
	node.addEventListener('pointerleave', leaveNode);
	node.addEventListener('pointerdown', down);
	node.addEventListener('pointerup', cancel);
	node.addEventListener('pointercancel', cancel);
	node.addEventListener('pointermove', move);
	node.addEventListener('click', click, true);
	node.addEventListener('contextmenu', context);
	window.addEventListener('pointerdown', outside, true);
	return {
		update(next: () => TipContent | null) {
			getter = next;
		},
		destroy() {
			clearTimeout(timer);
			hide();
			node.removeEventListener('pointerenter', enter);
			node.removeEventListener('pointerleave', leaveNode);
			node.removeEventListener('pointerdown', down);
			node.removeEventListener('pointerup', cancel);
			node.removeEventListener('pointercancel', cancel);
			node.removeEventListener('pointermove', move);
			node.removeEventListener('click', click, true);
			node.removeEventListener('contextmenu', context);
			window.removeEventListener('pointerdown', outside, true);
		}
	};
}
