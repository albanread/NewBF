// NewBF corlib: a view of bytes. `Span<uint8>` and `Span<char8>` are types of
// their own (N41), each with its methods; only a program that names bytes is
// compiled with both.
extension StringView {
	public this(Span<uint8> data) { this.mPtr = (char8*)data.Ptr; this.mLength = data.Length; }
	public Span<uint8> ToRawData() { return .((uint8*)this.mPtr, this.mLength); }
	// N42: as upstream, where a view is a `Span<char8>`.
	public static implicit operator Span<char8>(StringView view) { return .(view.mPtr, view.mLength); }
}

extension String {
	public static implicit operator Span<char8>(String str)
	{
		if (str === null)
			return .((char8*)null, 0);
		return .(str.Ptr, str.Length);
	}
}
