// expect: 0
// N21: upstream corlib signatures: `List<T>(int capacity)` (a derived list
// chains to it with `: base(capacity)`, TypedAllocatorMixins.bf:13) and
// `Internal.StdMalloc`/`StdFree` (AppendDebugInfo.bf:22).
class Program {
	class TrackedList : List<int32> {
		public this(int capacity) : base(capacity) {}
	}
	public static int32 Main() {
		int bad = 0;
		TrackedList tl = scope .(2000);
		for (int i < 2000) { tl.Add((int32)i); }
		if (tl.Count != 2000 || tl[1999] != 1999) { bad |= 1; }
		List<int> z = scope .(0);
		z.Add(7); z.Add(8);
		if (z.Count != 2 || z[1] != 8) { bad |= 2; }
		uint8* p = (uint8*)Internal.StdMalloc(64);
		Internal.MemSet(p, 0, 64);
		p[63] = 5;
		if (p[0] != 0 || p[63] != 5) { bad |= 4; }
		Internal.StdFree(p);
		return (int32)bad;
	}
}
