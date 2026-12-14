// NewBF corlib: texts and one character of any size (N43), by upstream's API:
// read by a program that has a `char32`, a `char16` or an `'é'`.
extension StringView {
	public bool StartsWith(char32 c) {
		let one = scope String();
		one.Append(c, 1);
		return this.StartsWith(StringView(one));
	}
	public bool EndsWith(char32 c) {
		let one = scope String();
		one.Append(c, 1);
		return this.EndsWith(StringView(one));
	}
}

extension String {
	public bool StartsWith(char32 c) { return StringView(this).StartsWith(c); }
	public bool EndsWith(char32 c) { return StringView(this).EndsWith(c); }
	public void Insert(int idx, char32 c) { this.Insert(idx, c, 1); }
	public void Insert(int idx, char32 c, int count) {
		let all = scope String();
		all.Append(c, count);
		this.Insert(idx, StringView(all));
	}
	public void PadLeft(int totalWidth, char32 c) { this.Insert(0, c, Math.Max(totalWidth - this.Length, 0)); }
	public void PadRight(int totalWidth, char32 c) { this.Append(c, totalWidth - this.Length); }
}
