// rules.md (the single source of the rules) parsed into blocks for the rules panel.

import source from '../../../rules.md?raw';

export type Inline = { text: string; bold: boolean }[];
export type Block =
	| { kind: 'heading'; level: number; text: string; id: string }
	| { kind: 'paragraph'; inline: Inline }
	| { kind: 'list'; items: { inline: Inline; children: Inline[] }[] };

export function slug(text: string) {
	return text
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, '-')
		.replace(/^-|-$/g, '');
}

function inline(text: string): Inline {
	return text
		.split(/\*\*(.+?)\*\*/)
		.map((part, i) => ({ text: part, bold: i % 2 === 1 }))
		.filter((part) => part.text !== '');
}

/** A small Markdown subset: headings, paragraphs, lists with one nesting level, **bold**. */
export function parse(md: string): Block[] {
	const blocks: Block[] = [];
	let paragraph: string[] = [];
	let list: Extract<Block, { kind: 'list' }> | null = null;
	const flush = () => {
		if (paragraph.length) blocks.push({ kind: 'paragraph', inline: inline(paragraph.join(' ')) });
		paragraph = [];
		list = null;
	};
	for (const line of md.split('\n')) {
		const heading = line.match(/^(#{1,6})\s+(.*)$/);
		const item = line.match(/^(\s*)- (.*)$/);
		if (heading) {
			flush();
			blocks.push({
				kind: 'heading',
				level: heading[1].length,
				text: heading[2],
				id: slug(heading[2])
			});
		} else if (item) {
			if (paragraph.length) flush();
			if (item[1].length > 0 && list && list.items.length) {
				list.items[list.items.length - 1].children.push(inline(item[2]));
			} else {
				if (!list) {
					list = { kind: 'list', items: [] };
					blocks.push(list);
				}
				list.items.push({ inline: inline(item[2]), children: [] });
			}
		} else if (line.trim() === '') {
			flush();
		} else {
			list = null;
			paragraph.push(line.trim());
		}
	}
	flush();
	return blocks;
}

export const RULES = parse(source);

/** The id of the rules section about a card value (joker: 100). */
export function cardSection(value: number): string | undefined {
	const prefix = value === 100 ? 'joker' : `${value}:`;
	for (const b of RULES) {
		if (b.kind === 'heading' && b.level === 3 && b.text.toLowerCase().startsWith(prefix))
			return b.id;
	}
	return undefined;
}
