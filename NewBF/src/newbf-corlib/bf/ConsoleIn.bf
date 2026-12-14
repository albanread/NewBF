// NewBF corlib: Console.In (N44): standard input as a StreamReader.
class ConsoleInput : Stream {
	[LinkName("newbf_console_read_byte")] static extern int32 ReadByte();
	int64 mPosition;

	public override int64 Position { get { return mPosition; } set { } }
	public override int64 Length { get { return mPosition; } }
	public override bool CanRead { get { return true; } }
	public override bool CanWrite { get { return false; } }
	// (A line at a time: what follows it may not be typed yet, and is there
	// for `Console.ReadLine`.)
	public override Result<int> TryRead(Span<uint8> data) {
		int n = 0;
		while (n < data.Length) {
			int32 c = ReadByte();
			if (c < 0) { break; }
			data[n++] = (uint8)c;
			if (c == 10) { break; }
		}
		mPosition += n;
		return .Ok(n);
	}
	public override Result<int> TryWrite(Span<uint8> data) { return .Err; }
	public override Result<void> Close() { return .Ok; }
}

extension Console {
	static StreamReader sIn ~ delete _;
	public static StreamReader In {
		get {
			if (sIn == null) {
				sIn = new StreamReader(new ConsoleInput());
				sIn.mOwnsStream = true;
			}
			return sIn;
		}
	}
}
