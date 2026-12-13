// NewBF corlib: `Trim`, `TrimStart` and `TrimEnd` of one character (N41), by
// upstream's API.
static class TrimChar {
	/// How many of the characters at one end of `p` are `c`, in bytes.
	public static int Count(char8* p, int length, char32 c, bool atEnd) {
		char8[4] u = default;
		int n = 1;
		uint32 v = (uint32)c;
		if (v < 0x80) { u[0] = (char8)v; }
		else if (v < 0x800) { u[0] = (char8)(0xC0 | v >> 6); u[1] = (char8)(0x80 | v & 0x3F); n = 2; }
		else if (v < 0x10000) { u[0] = (char8)(0xE0 | v >> 12); u[1] = (char8)(0x80 | v >> 6 & 0x3F); u[2] = (char8)(0x80 | v & 0x3F); n = 3; }
		else {
			u[0] = (char8)(0xF0 | v >> 18); u[1] = (char8)(0x80 | v >> 12 & 0x3F);
			u[2] = (char8)(0x80 | v >> 6 & 0x3F); u[3] = (char8)(0x80 | v & 0x3F);
			n = 4;
		}
		int at = 0;
		while (at + n <= length) {
			char8* q = atEnd ? p + (length - at - n) : p + at;
			for (int i < n) { if (q[i] != u[i]) { return at; } }
			at += n;
		}
		return at;
	}
}

extension String {
	public void TrimStart(char32 trimChar) {
		int n = TrimChar.Count(this.Ptr, this.Length, trimChar, false);
		if (n > 0) { this.Remove(0, n); }
	}
	public void TrimEnd(char32 trimChar) {
		int n = TrimChar.Count(this.Ptr, this.Length, trimChar, true);
		if (n > 0) { this.Remove(this.Length - n, n); }
	}
	public void Trim(char32 trimChar) { this.TrimStart(trimChar); this.TrimEnd(trimChar); }
	public void TrimStart(char8 trimChar) { this.TrimStart((char32)trimChar); }
	public void TrimEnd(char8 trimChar) { this.TrimEnd((char32)trimChar); }
	public void Trim(char8 trimChar) { this.TrimStart((char32)trimChar); this.TrimEnd((char32)trimChar); }
}

extension StringView {
	public void TrimStart(char32 trimChar) mut {
		int n = TrimChar.Count(this.Ptr, this.Length, trimChar, false);
		if (n > 0) { this.mPtr += n; this.mLength -= n; }
	}
	public void TrimEnd(char32 trimChar) mut {
		int n = TrimChar.Count(this.Ptr, this.Length, trimChar, true);
		if (n > 0) { this.mLength -= n; }
	}
	public void Trim(char32 trimChar) mut { this.TrimStart(trimChar); this.TrimEnd(trimChar); }
	public void TrimStart(char8 trimChar) mut { this.TrimStart((char32)trimChar); }
	public void TrimEnd(char8 trimChar) mut { this.TrimEnd((char32)trimChar); }
	public void Trim(char8 trimChar) mut { this.TrimStart((char32)trimChar); this.TrimEnd((char32)trimChar); }
}
