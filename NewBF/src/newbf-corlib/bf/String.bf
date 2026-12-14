// NewBF corlib — System.String (Milestone A: separate-buffer, no append-alloc).
// Owns a char8* buffer allocated through Internal and grows it on Append. The
// single-allocation/SSO fidelity (Milestone B) arrives later — see CORETYPES.md.
class String {
	char8* mPtr;
	int mLength;
	int mCapacity;

	public this() {
		this.mCapacity = 4;
		this.mPtr = Internal.Malloc(this.mCapacity);
		this.mLength = 0;
	}
	public this(char8* s) {
		int n = 0;
		while (s[n] != 0) { n = n + 1; }
		this.mCapacity = n + 1;
		this.mPtr = Internal.Malloc(this.mCapacity);
		Internal.MemCpy(this.mPtr, s, n);
		this.mLength = n;
	}
	// N9: a copy of another String (upstream's `scope String(s)`).
	public this(String s) {
		int n = s.mLength;
		this.mCapacity = n + 1;
		this.mPtr = Internal.Malloc(this.mCapacity);
		Internal.MemCpy(this.mPtr, s.mPtr, n);
		this.mLength = n;
	}
	// N37: a copy of a view.
	public this(StringView s, int offset, int length) : this(StringView(s.mPtr + offset, length)) { }
	// N40: upstream's others.
	public this(StringView s, int offset) : this(s.Substring(offset)) { }
	public this(String s, int offset) : this(StringView(s).Substring(offset)) { }
	public this(String s, int offset, int length) : this(StringView(s).Substring(offset, length)) { }
	public this(char8* s, int length) : this(StringView(s, length)) { }
	public this(char8[] s, int offset, int length) : this(StringView(s, offset, length)) { }
	public this(Span<char8> s) : this(StringView(s.Ptr, s.Length)) { }
	public this(char8 c, int count) : this(count) { for (int i = 0; i < count; i++) { this.Append(c); } }
	public this(params StringView[] strs) : this() { for (int i = 0; i < strs.Count; i++) { StringView v = strs[i]; this.Append(v); } }
	public this(StringView s) {
		int n = s.mLength;
		this.mCapacity = n + 1;
		this.mPtr = Internal.Malloc(this.mCapacity);
		Internal.MemCpy(this.mPtr, s.mPtr, n);
		this.mLength = n;
	}
	// N30: an empty string with room for `capacity` chars (upstream's
	// `String(int count)`; declared after the `char8*` one, which a literal
	// uses).
	public this(int capacity) {
		this.mCapacity = capacity < 4 ? 4 : capacity;
		this.mPtr = Internal.Malloc(this.mCapacity);
		this.mLength = 0;
	}
	public ~this() {
		if (this.mCapacity == 0) { Runtime.FatalError("a string literal cannot be deleted: it is the program's own"); }
		if (this.mCapacity > 0) { Internal.Free(this.mPtr); }
	}
	public int AllocSize { get { return this.mCapacity; } }

	public int Length() { return this.mLength; }
	// N7: upstream's `Length` is a property; NewBF keeps the method beside it.
	public int Length { get { return this.mLength; } }
	public bool IsEmpty { get { return this.mLength == 0; } }
	public char8 CharAt(int i) { return this.mPtr[i]; }
	// Indexer: `s[i]` is the i-th char (read-only). Assumes a valid index.
	public char8 this[int i] {
		get { return this.mPtr[i]; }
		set {
			if (this.mCapacity == 0) { this.Grow(); }
			this.mPtr[i] = value;
		}
	}
	public char8 this[Index index] { get { return this.mPtr[index.Get(this.mLength)]; } }
	public StringView this[IndexRange range] { get { return StringView(this)[range]; } }
	public Span<char8> RawChars { get { return Span<char8>(this.mPtr, this.mLength); } }
	// The raw buffer, for length-based I/O (e.g. Console.Write over WriteFile).
	public char8* Ptr() { return this.mPtr; }
	public char8* Ptr { get { return this.mPtr; } }

	// Concatenation: `a + b` builds a new owned String of a's bytes then b's.
	// Selected over any other `+` because both operands are String.
	public static String operator+(String a, String b) {
		String r = new String();
		r.Append(a);
		r.Append(b);
		return r;
	}
	// `a + c` appends a single char to a copy of `a`.
	public static String operator+(String a, char8 c) {
		String r = new String();
		r.Append(a);
		r.Append(c);
		return r;
	}

	// Value equality: same length and same bytes.
	// N37: `a == b` calls this, so either may be null.
	public bool Equals(String other) {
		if (this == null || other == null) { return this == null && other == null; }
		if (this.mLength != other.Length()) { return false; }
		for (int i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] != other.CharAt(i)) { return false; }
		}
		return true;
	}

	// N9: equality with `n` raw chars (`s == "lit"` lowers to this).
	public bool EqualsChars(char8* p, int n) {
		if (this == null) { return false; }
		if (this.mLength != n) { return false; }
		for (int i = 0; i < n; i++) {
			if (this.mPtr[i] != p[i]) { return false; }
		}
		return true;
	}

	// N37: the same for NUL-ended chars (`var t = "lit"; s == t`), and for two
	// such texts.
	public bool EqualsCStr(char8* p) {
		if (this == null || p == null) { return this == null && p == null; }
		for (int i = 0; i < this.mLength; i++) {
			if (p[i] == 0 || this.mPtr[i] != p[i]) { return false; }
		}
		return p[this.mLength] == 0;
	}
	public static bool SameCStr(char8* a, char8* b) {
		if (a == null || b == null) { return a == null && b == null; }
		int i = 0;
		while (a[i] != 0 && a[i] == b[i]) { i++; }
		return a[i] == b[i];
	}

	// N7: content hash (djb2 over the bytes), consistent with Equals.
	public int GetHashCode() {
		int h = 5381;
		for (int i = 0; i < this.mLength; i++) {
			h = h * 33 + (int)this.mPtr[i];
		}
		return h;
	}

	// Index of the first occurrence of `c`, or -1 if not present.
	public int IndexOf(char8 c) {
		for (int32 i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] == c) { return i; }
		}
		return -1;
	}
	// Whether `c` occurs anywhere in the string.
	public bool Contains(char8 c) {
		return this.IndexOf(c) >= 0;
	}

	// Whether this string begins with `prefix` (byte-for-byte).
	// N46: a null text is an empty one here, as upstream's StringView makes it.
	public bool StartsWith(StringView prefix) { return StringView(this).StartsWith(prefix, .Ordinal); }
	public bool StartsWith(String prefix) {
		if (prefix === null) { return true; }
		int n = prefix.Length();
		if (n > this.mLength) { return false; }
		for (int i = 0; i < n; i++) {
			if (this.mPtr[i] != prefix.CharAt(i)) { return false; }
		}
		return true;
	}
	public bool StartsWith(char8 c) { return this.mLength > 0 && this.mPtr[0] == c; }
	public bool EndsWith(char8 c) { return this.mLength > 0 && this.mPtr[this.mLength - 1] == c; }
	// Whether this string ends with `suffix` (byte-for-byte).
	public bool EndsWith(StringView suffix) { return StringView(this).EndsWith(suffix, .Ordinal); }
	public bool EndsWith(String suffix) {
		if (suffix === null) { return true; }
		int n = suffix.Length();
		if (n > this.mLength) { return false; }
		int off = this.mLength - n;
		for (int i = 0; i < n; i++) {
			if (this.mPtr[off + i] != suffix.CharAt(i)) { return false; }
		}
		return true;
	}

	// N40: as upstream, a view of part of the text (it was a copy).
	public StringView Substring(int start) { return StringView(this).Substring(start); }
	public StringView Substring(int start, int len) { return StringView(this).Substring(start, len); }

	// Index of the first occurrence of `needle` (byte-for-byte), or -1. The empty
	// needle matches at 0. Naive O(n*m) scan — fine for the corlib slice.
	public int IndexOf(StringView needle) { return StringView(this).IndexOf(needle, 0, false); }
	public int IndexOf(String needle) {
		if (needle === null) { return 0; }
		int32 n = needle.Length();
		if (n == 0) { return 0; }
		for (int32 i = 0; i + n <= this.mLength; i++) {
			bool hit = true;
			for (int32 j = 0; j < n; j++) {
				if (this.mPtr[i + j] != needle.CharAt(j)) { hit = false; break; }
			}
			if (hit) { return i; }
		}
		return -1;
	}

	// N9: in place, as upstream: ASCII letters upper-/lower-cased; other bytes
	// pass through.
	public void ToUpper() {
		for (int32 i = 0; i < this.mLength; i++) {
			char8 c = this.mPtr[i];
			if (c >= 'a' && c <= 'z') { if (this.mCapacity == 0) { this.Grow(); } this.mPtr[i] = c - 32; }
		}
	}
	public void ToLower() {
		for (int32 i = 0; i < this.mLength; i++) {
			char8 c = this.mPtr[i];
			if (c >= 'A' && c <= 'Z') { if (this.mCapacity == 0) { this.Grow(); } this.mPtr[i] = c + 32; }
		}
	}

	static bool IsWs(char8 c) {
		return c == ' ' || c == '\t' || c == '\n' || c == '\r';
	}
	// N9: in place, as upstream: leading and/or trailing ASCII whitespace
	// removed.
	public void Trim() {
		this.TrimEnd();
		this.TrimStart();
	}
	public void TrimStart() {
		int lo = 0;
		while (lo < this.mLength && String.IsWs(this.mPtr[lo])) { lo = lo + 1; }
		if (lo == 0) { return; }
		if (this.mCapacity == 0) { this.Grow(); }
		for (int i = lo; i < this.mLength; i++) { this.mPtr[i - lo] = this.mPtr[i]; }
		this.mLength = this.mLength - lo;
	}
	public void TrimEnd() {
		while (this.mLength > 0 && String.IsWs(this.mPtr[this.mLength - 1])) { if (this.mCapacity == 0) { this.Grow(); } this.mLength = this.mLength - 1; }
	}

	// N40: in place, as upstream (it gave a new String).
	public void Replace(char8 from, char8 to) {
		for (int i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] == from) { if (this.mCapacity == 0) { this.Grow(); } this.mPtr[i] = to; }
		}
	}
	// The number of times `c` occurs in the string.
	public int Count(char8 c) {
		int32 n = 0;
		for (int32 i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] == c) { n = n + 1; }
		}
		return n;
	}
	// Index of the last occurrence of `c`, or -1 if not present.
	public int LastIndexOf(char8 c) {
		for (int32 i = this.mLength - 1; i >= 0; i--) {
			if (this.mPtr[i] == c) { return i; }
		}
		return -1;
	}

	public void Append(char8 c) {
		if (this.mLength >= this.mCapacity) { this.Grow(); }
		this.mPtr[this.mLength] = c;
		this.mLength = this.mLength + 1;
	}
	// Append the bytes of a NUL-terminated C string (`char8*`), up to but not
	// including the terminator — mirrors the `String(char8*)` ctor's NUL loop,
	// delegating to Append(char8) per character so growth is handled. Selected
	// over Append(String)/Append(char8) because `s` is a `char8*` (e.g. a string
	// literal or `FieldInfo.GetName()`), not a String or char8.
	public void Append(char8* s) {
		int i = 0;
		while (s[i] != 0) {
			this.Append(s[i]);
			i = i + 1;
		}
	}
	// Append-overloaded by argument type: this appends a whole String by
	// delegating to Append(char8) per character — selected over Append(char8)
	// because `other` is a String, not a char8.
	public void Append(String other) {
		// (`s.Append(s)`: it grows while it is read.)
		int n = other.mLength;
		for (int i = 0; i < n; i++) {
			this.Append(other.CharAt(i));
		}
	}
	// Append the decimal rendering of `n` (e.g. -1024 → "-1024"). Selected over
	// the char8/String overloads by the argument's type. Negative values emit a
	// leading '-' then the digits of the magnitude; zero emits "0".
	public void Append(StringView other) {
		// N39: a part of this string itself moves when the buffer grows.
		int at = (int)(void*)other.mPtr - (int)(void*)this.mPtr;
		if (at >= 0 && at < this.mLength) {
			int n = other.mLength;
			for (int i = 0; i < n; i++) { this.Append(this.mPtr[at + i]); }
			return;
		}
		for (int i = 0; i < other.mLength; i = i + 1) {
			this.Append(other.mPtr[i]);
		}
	}

	// N38: upstream's `Append(params Span<StringView> strings)` and the parts of
	// a string.
	public void Append(StringView a, StringView b) { this.Append(a); this.Append(b); }
	public void Append(StringView a, StringView b, StringView c) { this.Append(a, b); this.Append(c); }
	public void Append(StringView a, StringView b, StringView c, StringView d) { this.Append(a, b); this.Append(c, d); }
	public void Append(StringView a, StringView b, StringView c, StringView d, StringView e) { this.Append(a, b, c); this.Append(d, e); }
	public void Append(StringView a, StringView b, StringView c, StringView d, StringView e, StringView f, params StringView[] more) {
		this.Append(a, b, c);
		this.Append(d, e, f);
		for (int i = 0; i < more.Count; i++) { this.Append(more[i]); }
	}
	public void Append(String s, int offset) { this.Append(StringView(s).Substring(offset)); }
	public void Append(String s, int offset, int length) { this.Append(StringView(s).Substring(offset, length)); }
	public void Append(StringView s, int offset) { this.Append(s.Substring(offset)); }
	public void Append(StringView s, int offset, int length) { this.Append(s.Substring(offset, length)); }
	public void Append(char8* p, int length) { this.Append(StringView(p, length)); }
	public void Append(char8 c, int count) { for (int i = 0; i < count; i++) { this.Append(c); } }
	public void Append(char32 c, int count) { for (int i = 0; i < count; i++) { this.Append(c); } }
	public void Remove(int start, int length) {
		Runtime.Assert(start >= 0 && length >= 0 && start + length <= this.mLength, "String.Remove: the range is not in the text");
		if (this.mCapacity == 0) { this.Grow(); }
		Internal.MemMove(this.mPtr + start, this.mPtr + start + length, this.mLength - start - length);
		this.mLength = this.mLength - length;
	}
	public void Remove(int at) { this.Remove(at, 1); }
	public void RemoveToEnd(int start) { this.Remove(start, this.mLength - start); }
	public void RemoveFromEnd(int length) { this.Remove(this.mLength - length, length); }
	public void Insert(int at, StringView s) {
		String r = scope String(StringView(this.mPtr, at));
		r.Append(s);
		r.Append(StringView(this.mPtr + at, this.mLength - at));
		this.Set(r);
	}
	public void Insert(int at, char8 c) { this.Insert(at, c, 1); }
	public void Insert(int at, char8 c, int count) {
		for (int i = 0; i < count; i++) { this.Append(c); }
		for (int i = this.mLength - 1; i >= at + count; i--) { this.mPtr[i] = this.mPtr[i - count]; }
		for (int i = 0; i < count; i++) { this.mPtr[at + i] = c; }
	}
	public void Reserve(int n) { while (this.mCapacity < n) { this.Grow(); } }
	// The text with a NUL after it.
	public char8* CStr() {
		if (this.mCapacity <= 0) { return this.mPtr; }
		if (this.mLength >= this.mCapacity) { this.Grow(); }
		this.mPtr[this.mLength] = (char8)0;
		return this.mPtr;
	}
	// N44: what a `String` is where a `char8*` is wanted.
	public static char8* CharsOf(String s) {
		if (s == null) { return null; }
		if (s.mCapacity == 0) { return s.mPtr; }
		if (s.mLength >= s.mCapacity) { s.Grow(); }
		s.mPtr[s.mLength] = (char8)0;
		return s.mPtr;
	}
	public int IndexOf(char8 c, int start) { return StringView(this).IndexOf(c, start); }
	public int IndexOf(StringView find, int start) { return StringView(this).IndexOf(find, start, false); }
	public int IndexOf(StringView find, bool ignoreCase) { return StringView(this).IndexOf(find, 0, ignoreCase); }
	public int IndexOf(StringView find, int start, bool ignoreCase) { return StringView(this).IndexOf(find, start, ignoreCase); }
	public static bool Equals(String a, String b, StringComparison how = .Ordinal) { return a == null || b == null ? a == null && b == null : StringView(a).Equals(StringView(b), how); }
	public bool Equals(StringView other, StringComparison how) { return StringView(this).Equals(other, how); }
	public bool StartsWith(StringView other, StringComparison how) { return StringView(this).StartsWith(other, how); }
	public bool EndsWith(StringView other, StringComparison how) { return StringView(this).EndsWith(other, how); }
	public int CompareTo(StringView other) { return String.Compare(this, other, false); }
	public int CompareTo(StringView other, bool ignoreCase) { return String.Compare(this, other, ignoreCase); }
	// `a < b`, `a <=> b`: by the bytes.
	public static int operator<=>(String a, String b) { return String.Compare(a, b, false); }
	public static int Compare(StringView a, StringView b) { return String.Compare(a, b, false); }
	// By bytes (letter case folded with `ignoreCase`): < 0, 0 or > 0.
	public static int Compare(StringView a, StringView b, bool ignoreCase) {
		int n = a.mLength < b.mLength ? a.mLength : b.mLength;
		for (int i = 0; i < n; i++) {
			char8 x = a.mPtr[i];
			char8 y = b.mPtr[i];
			if (ignoreCase) { x = String.Lower(x); y = String.Lower(y); }
			if (x != y) { return (int)x - (int)y; }
		}
		return a.mLength - b.mLength;
	}
	public static bool IsNullOrEmpty(String s) { return s === null || s.mLength == 0; }

	public void Append(int n) {
		if (n < 0) {
			// (N43: `-int64.MinValue` is itself.)
			this.Append('-');
			if (n <= -10) { this.AppendDigits(-(n / 10)); }
			this.Append('0' + -(n % 10));
		} else {
			this.AppendDigits(n);
		}
	}
	// Append `true`/`false`. Selected over the other overloads by argument type;
	// useful for interpolation holes (`$"ok={flag}"`).
	public void Append(double v) { NumberFormat.AppendFloat(this, v, -1); }
	public void Append(float v) { NumberFormat.AppendFloat(this, v, -2); }
	// N40: `True` and `False`, as upstream's `Boolean.ToString`.
	public void Append(bool b) {
		if (b) {
			this.Append('T'); this.Append('r'); this.Append('u'); this.Append('e');
		} else {
			this.Append('F'); this.Append('a'); this.Append('l');
			this.Append('s'); this.Append('e');
		}
	}
	// Append n's decimal digits most-significant-first: recurse on the high
	// digits before appending the current low one. Assumes n >= 0.
	void AppendDigits(int n) {
		if (n >= 10) {
			this.AppendDigits(n / 10);
		}
		int d = n % 10;
		char8 c = '0' + d;
		this.Append(c);
	}
	void Grow() {
		// (N47: see StringRefer.bf.)
		if (this.mCapacity < 0) { Runtime.FatalError("a string that refers to a text of another's cannot grow: make a String of it first (scope String(text))"); }
		if (this.mCapacity == 0) { Runtime.FatalError("a string literal cannot be changed: make a String of it first (scope String(text))"); }
		int nc = this.mCapacity * 2;
		char8* nb = Internal.Malloc(nc);
		Internal.MemCpy(nb, this.mPtr, this.mLength);
		Internal.Free(this.mPtr);
		this.mPtr = nb;
		this.mCapacity = nc;
	}

	// ---- N7: upstream-shaped helpers -----------------------------------
	// Empty the string (keeps the buffer).
	public void Clear() {
		if (this.mCapacity <= 0) {
			if (this.mLength == 0) { return; }
			if (this.mCapacity == 0) { this.Grow(); }
			this.mLength = 0;
			return;
		}
		this.mLength = 0;
		this.mPtr[0] = (char8)0;
	}
	// N29: upstream's `Set(StringView)`: the string becomes a copy of `v`
	// (`v` may be a view of this string's own start).
	public void Set(StringView v) {
		if (v.mPtr == this.mPtr && v.mLength <= this.mLength) {
			if (v.mLength == this.mLength) { return; }
			if (this.mCapacity == 0) { this.Grow(); }
			this.mLength = v.mLength;
			if (this.mCapacity > 0) { this.mPtr[v.mLength] = (char8)0; }
			return;
		}
		this.Clear();
		for (int i = 0; i < v.mLength; i++) {
			this.Append(v.mPtr[i]);
		}
	}
	// Append `this` to `outStr` (the ToString every formatter calls).
	public void ToString(String outStr) { outStr.Append(this); }
	public bool Contains(StringView needle, bool ignoreCase) { return StringView(this).IndexOf(needle, ignoreCase) >= 0; }
	public bool Contains(StringView needle) { return StringView(this).IndexOf(needle, 0, false) >= 0; }
	public bool Contains(String needle) { return this.IndexOf(needle) >= 0; }
	// In place: every occurrence of `find` becomes `replace` (upstream's
	// `Replace(StringView, StringView)`).
	public void Replace(String find, String replace) {
		if (find.Length() == 0) { return; }
		String r = new String();
		int i = 0;
		while (i < this.mLength) {
			bool hit = i + find.Length() <= this.mLength;
			for (int k = 0; hit && k < find.Length(); k++) {
				if (this.mPtr[i + k] != find.CharAt(k)) { hit = false; }
			}
			if (hit) {
				r.Append(replace);
				i = i + find.Length();
			} else {
				r.Append(this.mPtr[i]);
				i = i + 1;
			}
		}
		this.Clear();
		this.Append(r);
		delete r;
	}
	// Upstream `AppendF`: composite formatting (Format.bf).
	public Result<void> AppendF(StringView fmt, params FormatArg[] args) {
		NumberFormat.AppendFormat(this, fmt, args);
		return .Ok;
	}
	// A new String (the caller owns it) holding the formatted text.
	public static String Format(StringView fmt, params FormatArg[] args) {
		String s = new String();
		NumberFormat.AppendFormat(s, fmt, args);
		return s;
	}
	public bool Equals(String other, bool ignoreCase) {
		if (!ignoreCase) { return this.Equals(other); }
		if (this.mLength != other.Length()) { return false; }
		for (int i = 0; i < this.mLength; i++) {
			if (String.Lower(this.mPtr[i]) != String.Lower(other.CharAt(i))) { return false; }
		}
		return true;
	}
	static char8 Lower(char8 c) {
		if (c >= 'A' && c <= 'Z') { return (char8)((int)c + 32); }
		return c;
	}
}
