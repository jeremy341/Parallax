// Which one part of a chart is being read: pointed at, focused with the keyboard, or pressed to stay.
export class Picking {
	hover = $state<string | null>(null);
	focus = $state<string | null>(null);
	pinned = $state<string | null>(null);

	get id() {
		return this.hover ?? this.focus ?? this.pinned;
	}
	/** True for every part except the one being read, so it can step back. */
	dims(id: string) {
		return this.id !== null && this.id !== id;
	}
	toggle(id: string) {
		this.pinned = this.pinned === id ? null : id;
	}
	clear() {
		this.hover = this.focus = this.pinned = null;
	}
}
