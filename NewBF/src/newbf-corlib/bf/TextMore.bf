// NewBF corlib: the parts of String and StringView that few programs use. A
// program that names none of them is compiled without this file.
extension String {
	public void PadLeft(int totalWidth) { this.PadLeft(totalWidth, ' '); }
	public void PadLeft(int totalWidth, char8 with) {
		if (totalWidth > this.mLength) { this.Insert(0, with, totalWidth - this.mLength); }
	}
	public void PadRight(int totalWidth) { this.PadRight(totalWidth, ' '); }
	public void PadRight(int totalWidth, char8 with) {
		if (totalWidth > this.mLength) { this.Append(with, totalWidth - this.mLength); }
	}

	/// The texts one after another, `separator` between them.
	public void Join(StringView separator, params Span<StringView> values) {
		for (int i = 0; i < values.Length; i++) {
			if (i > 0) { this.Append(separator); }
			this.Append(values[i]);
		}
	}
	public void Join(StringView separator, Span<String> values) {
		for (int i = 0; i < values.Length; i++) {
			if (i > 0) { this.Append(separator); }
			this.Append(values[i]);
		}
	}
	public void Join(StringView separator, ListEnumerator<String> values) {
		var values;
		for (bool more = values.MoveNext(), first = true; more; more = values.MoveNext()) {
			if (!first) { this.Append(separator); }
			first = false;
			this.Append(values.Current);
		}
	}
	public void Join(StringView separator, ListEnumerator<StringView> values) {
		var values;
		for (bool more = values.MoveNext(), first = true; more; more = values.MoveNext()) {
			if (!first) { this.Append(separator); }
			first = false;
			this.Append(values.Current);
		}
	}

	/// N44: of any other enumerator (`dict.Keys`).
	public void Join(StringView separator, IEnumerator<String> values) {
		bool first = true;
		while (values.GetNext() case .Ok(let v)) {
			if (!first) { this.Append(separator); }
			first = false;
			this.Append(v);
		}
	}
	/// N44: the texts of `objects`, one after another.
	public void Concat(params Object[] objects) {
		for (int i = 0; i < objects.Count; i++) { objects[i].ToString(this); }
	}

	public bool IsWhiteSpace { get { return StringView(this).IsWhiteSpace; } }
	public static bool IsNullOrWhiteSpace(String s) { return s === null || StringView(s).IsWhiteSpace; }
	public int IndexOfAny(char8[] targets) { return StringView(this).IndexOfAny(targets, 0, this.mLength); }
	public int IndexOfAny(char8[] targets, int start) { return StringView(this).IndexOfAny(targets, start, this.mLength - start); }
	public int IndexOfAny(char8[] targets, int start, int count) { return StringView(this).IndexOfAny(targets, start, count); }
	/// The characters, each of one to four bytes.
	public UTF8Enumerator DecodedChars { get { return UTF8Enumerator(this.mPtr, 0, this.mLength); } }
	public UTF8Enumerator DecodedChars(int start) { return UTF8Enumerator(this.mPtr, start, this.mLength); }

	/// The text in quotes, `"` and the control characters written `\"`, `\n`.
	public void Quote(String outString) { StringView(this).QuoteString(outString); }
	public static void QuoteString(char8* ptr, int length, String outString) { StringView(ptr, length).QuoteString(outString); }
	public static Result<void> UnQuoteString(char8* ptr, int length, String outString) { return StringView(ptr, length).UnQuoteString(outString); }
	public Result<void> Unquote(String outString) { return StringView(this).UnQuoteString(outString); }
}

extension StringView {
	public void RemoveFromStart(int length) mut {
		Runtime.Assert((uint)length <= (uint)this.mLength, "StringView: more is removed than there is");
		this.mPtr = this.mPtr + length;
		this.mLength = this.mLength - length;
	}
	public void RemoveFromEnd(int length) mut {
		Runtime.Assert((uint)length <= (uint)this.mLength, "StringView: more is removed than there is");
		this.mLength = this.mLength - length;
	}
	public void RemoveToEnd(int start) mut { this.mLength = start; }
	public void Adjust(int by) mut { this.mPtr = this.mPtr + by; this.mLength = this.mLength - by; }
	public StringView Slice(int index) { return StringView(this.mPtr + index, this.mLength - index); }
	public StringView Slice(int index, int length) { return StringView(this.mPtr + index, length); }
	public void CopyTo(Span<char8> destination) {
		Runtime.Assert(destination.Length >= this.mLength, "StringView.CopyTo: no room");
		Internal.MemMove(destination.Ptr, this.mPtr, this.mLength);
	}
	public char8* EndPtr { get { return this.mPtr + this.mLength; } }
	public bool IsNull { get { return this.mPtr == null; } }
	public bool IsWhiteSpace {
		get {
			for (int i = 0; i < this.mLength; i++) {
				if (!this.mPtr[i].IsWhiteSpace) { return false; }
			}
			return true;
		}
	}
	public int IndexOfAny(char8[] targets) { return this.IndexOfAny(targets, 0, this.mLength); }
	public int IndexOfAny(char8[] targets, int start) { return this.IndexOfAny(targets, start, this.mLength - start); }
	public int IndexOfAny(char8[] targets, int start, int count) {
		for (int i = start; i < start + count; i++) {
			for (int k = 0; k < targets.Count; k++) {
				if (this.mPtr[i] == targets[k]) { return i; }
			}
		}
		return -1;
	}
	public UTF8Enumerator DecodedChars { get { return UTF8Enumerator(this.mPtr, 0, this.mLength); } }

	public void QuoteString(String outString) {
		outString.Append('"');
		for (int i = 0; i < this.mLength; i++) {
			char8 c = this.mPtr[i];
			switch (c) {
			case '\0': outString.Append("\\0");
			case '\a': outString.Append("\\a");
			case '\b': outString.Append("\\b");
			case '\f': outString.Append("\\f");
			case '\n': outString.Append("\\n");
			case '\r': outString.Append("\\r");
			case '\t': outString.Append("\\t");
			case '\v': outString.Append("\\v");
			case '\\': outString.Append("\\\\");
			case '"': outString.Append("\\\"");
			default: outString.Append(c);
			}
		}
		outString.Append('"');
	}
	public Result<void> UnQuoteString(String outString) {
		if (this.mLength < 2 || this.mPtr[0] != '"' || this.mPtr[this.mLength - 1] != '"') { return .Err; }
		for (int i = 1; i < this.mLength - 1; i++) {
			char8 c = this.mPtr[i];
			if (c != '\\') { outString.Append(c); continue; }
			i++;
			if (i >= this.mLength - 1) { return .Err; }
			switch (this.mPtr[i]) {
			case '0': outString.Append('\0');
			case 'a': outString.Append('\a');
			case 'b': outString.Append('\b');
			case 'f': outString.Append('\f');
			case 'n': outString.Append('\n');
			case 'r': outString.Append('\r');
			case 't': outString.Append('\t');
			case 'v': outString.Append('\v');
			case '\\': outString.Append('\\');
			case '"': outString.Append('"');
			case '\'': outString.Append('\'');
			default: return .Err;
			}
		}
		return .Ok;
	}
}

/// The characters of a text in UTF-8. A byte that begins none is given alone.
struct UTF8Enumerator : IEnumerator<char32> {
	char8* mPtr;
	int mNextIndex;
	int mLength;
	char32 mChar;

	public this(char8* ptr, int start, int length) { mPtr = ptr; mNextIndex = start; mLength = length; mChar = 0; }
	public int NextIndex { get { return mNextIndex; } set mut { mNextIndex = value; } }
	public char32 Current { get { return mChar; } }
	public bool MoveNext() mut {
		if (mNextIndex >= mLength) { return false; }
		uint32 c = (uint8)mPtr[mNextIndex];
		mNextIndex++;
		int more = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0;
		if (more > 0 && mNextIndex + more <= mLength) {
			c &= (uint32)0x3F >> more;
			for (int k = 0; k < more; k++) {
				c = (c << 6) | ((uint32)(uint8)mPtr[mNextIndex] & 0x3F);
				mNextIndex++;
			}
		}
		mChar = (char32)c;
		return true;
	}
	public Result<char32> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(mChar);
	}
	public void Dispose() { }
}

extension Char32 {
	// N40: of the Latin, Greek and Cyrillic letters.
	static int Case(char32 self) {
		int c = (int)self;
		if ((c >= 'A' && c <= 'Z') || (c >= 0xC0 && c <= 0xDE && c != 0xD7) || (c >= 0x391 && c <= 0x3A9) || (c >= 0x410 && c <= 0x42F)) { return 32; }
		if ((c >= 'a' && c <= 'z') || (c >= 0xE0 && c <= 0xFE && c != 0xF7) || (c >= 0x3B1 && c <= 0x3C9 && c != 0x3C2) || (c >= 0x430 && c <= 0x44F)) { return -32; }
		if (c >= 0x400 && c <= 0x40F) { return 80; }
		if (c >= 0x450 && c <= 0x45F) { return -80; }
		return 0;
	}
	public static char32 ToLower(char32 self) { int by = Char32.Case(self); return by > 0 ? (char32)((int)self + by) : self; }
	public static char32 ToUpper(char32 self) { int by = Char32.Case(self); return by < 0 ? (char32)((int)self + by) : self; }
	public static bool IsLower(char32 self) { return Char32.Case(self) < 0 || (int)self == 0xDF; }
	public static bool IsUpper(char32 self) { return Char32.Case(self) > 0; }
	public static bool IsLetter(char32 self) {
		int c = (int)self;
		return Char32.Case(self) != 0 || c == 0xAA || c == 0xB5 || c == 0xBA || c == 0xDF || c == 0xFF || (c >= 0x100 && c <= 0x2AF) || (c >= 0x370 && c <= 0x1FFF && c != 0x37E && c != 0x387) || (c >= 0x3041 && c <= 0x9FFF) || (c >= 0xAC00 && c <= 0xD7A3);
	}
	public static bool IsNumber(char32 self) { return self >= '0' && self <= '9'; }
	public static bool IsDigit(char32 self) { return self >= '0' && self <= '9'; }
	public static bool IsLetterOrDigit(char32 self) { return Char32.IsLetter(self) || (self >= '0' && self <= '9'); }
	public static bool IsWhiteSpace(char32 self) {
		int c = (int)self;
		return (c >= 9 && c <= 13) || c == 32 || c == 0x85 || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000;
	}
	public static bool IsControl(char32 self) { return (int)self <= 0x1F || ((int)self >= 0x7F && (int)self <= 0x9F); }
}

extension Boolean {
	public const String TrueString = "True";
	public const String FalseString = "False";
}
