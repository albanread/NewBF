// NewBF corlib — System.IO.MemoryStream and FixedMemoryStream (N41), ported
// from upstream's IO/MemoryStream.bf (Copyright (c) 2019 BeefyTech LLC, MIT).
class MemoryStream : Stream {
	bool mOwns;
	List<uint8> mMemory ~ { if (mOwns) { delete _; } };
	int mPosition = 0;

	public this() { mOwns = true; mMemory = new List<uint8>(); }
	public this(int capacity) { mOwns = true; mMemory = new List<uint8>(capacity); }
	public this(List<uint8> memory, bool owns = true) { mOwns = owns; mMemory = memory; }

	public List<uint8> Memory { get { return mMemory; } }
	public override int64 Position {
		get { return mPosition; }
		set { mPosition = (int)value; }
	}
	public override int64 Length { get { return mMemory.Count; } }
	public override bool CanRead { get { return true; } }
	public override bool CanWrite { get { return true; } }

	public override Result<int> TryRead(Span<uint8> data) {
		if (data.Length == 0) { return .Ok(0); }
		int n = mMemory.Count - mPosition;
		if (n > data.Length) { n = data.Length; }
		if (n <= 0) { return .Ok(n); }
		Internal.MemCpy(data.Ptr, mMemory.Ptr + mPosition, n);
		mPosition += n;
		return .Ok(n);
	}
	public override Result<int> TryWrite(Span<uint8> data) {
		if (data.Length == 0) { return .Ok(0); }
		// (Past the end, what lies between is 0; upstream leaves it as it was.)
		while (mMemory.Count < mPosition + data.Length) { mMemory.Add(0); }
		Internal.MemCpy(mMemory.Ptr + mPosition, data.Ptr, data.Length);
		mPosition += data.Length;
		return .Ok(data.Length);
	}
	public override Result<void> Close() { return .Ok; }
	public override Result<void> SetLength(int64 length) {
		Runtime.Assert(mOwns);
		while (mMemory.Count > length) { mMemory.RemoveAt(mMemory.Count - 1); }
		while (mMemory.Count < length) { mMemory.Add(0); }
		if (mPosition >= length) { mPosition = (int)length; }
		return .Ok;
	}
	public void Clear() { mMemory.Clear(); mPosition = 0; }
}

// Over bytes of someone else's, of a length that stays.
class FixedMemoryStream : Stream {
	Span<uint8> mMemory;
	int mPosition = 0;

	public this(Span<uint8> memory) { mMemory = memory; }
	public Span<uint8> Memory { get { return mMemory; } }
	public override int64 Position {
		get { return mPosition; }
		set { mPosition = (int)value; }
	}
	public override int64 Length { get { return mMemory.Length; } }
	public override bool CanRead { get { return true; } }
	public override bool CanWrite { get { return true; } }

	public override Result<int> TryRead(Span<uint8> data) {
		if (data.Length == 0) { return .Ok(0); }
		int n = mMemory.Length - mPosition;
		if (n > data.Length) { n = data.Length; }
		if (n <= 0) { return .Ok(n); }
		Internal.MemCpy(data.Ptr, mMemory.Ptr + mPosition, n);
		mPosition += n;
		return .Ok(n);
	}
	public override Result<int> TryWrite(Span<uint8> data) {
		if (data.Length == 0) { return .Ok(0); }
		if (mPosition + data.Length > mMemory.Length) { return .Err; }
		Internal.MemCpy(mMemory.Ptr + mPosition, data.Ptr, data.Length);
		mPosition += data.Length;
		return .Ok(data.Length);
	}
	public override Result<void> Close() { return .Ok; }
}
