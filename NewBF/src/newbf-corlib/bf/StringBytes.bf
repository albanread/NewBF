// NewBF corlib: a view of bytes. `Span<uint8>` and `Span<char8>` are types of
// their own (N41), each with its methods; only a program that names bytes is
// compiled with both.
extension StringView {
	public this(Span<uint8> data) { this.mPtr = (char8*)data.Ptr; this.mLength = data.Length; }
}
