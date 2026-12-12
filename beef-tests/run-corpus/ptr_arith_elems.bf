// expect: 0
// N24: pointer arithmetic steps by elements, as in C and upstream Beef:
// `p + n`, `n + p`, `p - n`, `p += n`, `p -= n` on a `T*` move n elements,
// and `p - q` counts elements. They used to move n bytes.
struct Pair { public int64 mA; public int64 mB; }
struct Holder<T> {
	public T* mP;
	public T* At(int i) { return mP + i; }
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		int32[4] a = .(4, 5, 6, 7);
		int32* p = &a[0];
		int32* q = p + 1;
		if (*q != 5 || *(2 + p) != 6) bad |= 1;
		p += 3;
		if (*p != 7 || p - q != 2) bad |= 2;
		p -= 2;
		if (*p != 5 || *(p - 1) != 4) bad |= 4;
		Pair[2] ps = default;
		ps[1].mB = 9;
		Pair* pp = &ps[0];
		Pair* pn = pp + 1;
		if (pn.mB != 9) bad |= 8;
		Holder<int32> h = default;
		h.mP = &a[0];
		int32* at = h.At(3);
		if (*at != 7) bad |= 16;
		uint8* b = (uint8*)(void*)&a[0];
		if (*(b + 4) != 5) bad |= 32;
		return bad;
	}
}
