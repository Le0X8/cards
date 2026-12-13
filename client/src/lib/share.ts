// Invite links and copying, with fallbacks for plain-HTTP pages (e.g. on a phone in the LAN),
// where the clipboard API isn't available.

import { resolve } from '$app/paths';

/** The invite link, including the base path when the site lives in a subdirectory. */
export function inviteLink(code: string): string {
	return `${location.origin}${resolve('/')}?invite=${code}`;
}

export async function copyText(text: string): Promise<boolean> {
	try {
		if (navigator.clipboard && window.isSecureContext) {
			await navigator.clipboard.writeText(text);
			return true;
		}
	} catch {
		// fall through to the old way
	}
	const area = document.createElement('textarea');
	area.value = text;
	area.setAttribute('readonly', '');
	area.style.position = 'fixed';
	area.style.opacity = '0';
	document.body.appendChild(area);
	area.select();
	let ok: boolean;
	try {
		ok = document.execCommand('copy');
	} catch {
		ok = false;
	}
	area.remove();
	return ok;
}

/** The system share sheet, where available (mostly phones). */
export const canShare = () =>
	typeof navigator !== 'undefined' && typeof navigator.share === 'function';
