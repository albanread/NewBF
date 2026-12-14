// NewBF corlib: System.IO.StringStream (N44), by the names of upstream's
// IO/StringStream.bf (Copyright (c) 2019 BeefyTech LLC, MIT).
class StringStream : Stream {
	public enum StringViewInitKind { Copy, Reference }
	public enum StringInitKind { Copy, Reference, TakeOwnership }

	String mString;
	bool mOwns = true;
	int mPosition = 0;

	public this() { mString = new String(); }
	public this(StringView str, StringViewInitKind initKind) {
		// (Of a view, `Reference` is a copy too: a `String` of ours is not laid
		// over another's text.)
		mString = new String(str);
	}
	public this(String str, StringInitKind initKind) {
		mOwns = initKind != .Reference;
		mString = initKind == .Copy ? new String(str) : str;
	}
	public ~this() { if (mOwns) { delete mString; } }

	public StringView Content { get { return mString; } }
	public override int64 Position {
		get { return mPosition; }
		set { mPosition = (int)value; }
	}
	public override int64 Length { get { return mString.Length; } }
	public override bool CanRead { get { return true; } }
	public override bool CanWrite { get { return true; } }

	public override Result<int> TryRead(Span<uint8> data) {
		int n = Math.Min(data.Length, mString.Length - mPosition);
		if (n <= 0) { return .Ok(0); }
		Internal.MemCpy(data.Ptr, mString.Ptr + mPosition, n);
		mPosition += n;
		return .Ok(n);
	}
	public override Result<int> TryWrite(Span<uint8> data) {
		if (data.Length == 0) { return .Ok(0); }
		int grow = mPosition + data.Length - mString.Length;
		if (grow > 0) { mString.Append((char8)0, grow); }
		Internal.MemCpy(mString.Ptr + mPosition, data.Ptr, data.Length);
		mPosition += data.Length;
		return .Ok(data.Length);
	}
	public override Result<void> Close() { return .Ok; }
}
