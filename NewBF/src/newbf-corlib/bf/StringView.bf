// NewBF corlib — System.StringView (N27): a non-owning view of chars, the
// pointer and length of upstream's StringView (BeefLibs corlib String.bf,
// MIT, Copyright (c) 2019 BeefyTech LLC). A String converts to it
// implicitly; a string literal is a String, so it converts too.
enum StringComparison {
	CurrentCulture = 0,
	CurrentCultureIgnoreCase = 1,
	InvariantCulture = 2,
	InvariantCultureIgnoreCase = 3,
	Ordinal = 4,
	OrdinalIgnoreCase = 5
}

struct StringView {
	public char8* mPtr;
	public int mLength;

	public this() {
		this.mPtr = null;
		this.mLength = 0;
	}
	public this(String s) {
		if (s === null) { return; }
		this.mPtr = s.Ptr();
		this.mLength = s.Length();
	}
	public this(String s, int offset) {
		this.mPtr = s.Ptr() + offset;
		this.mLength = s.Length() - offset;
	}
	public this(String s, int offset, int length) {
		this.mPtr = s.Ptr() + offset;
		this.mLength = length;
	}
	// N40: upstream's others.
	public this(StringView s) { this.mPtr = s.mPtr; this.mLength = s.mLength; }
	public this(StringView s, int offset) { this.mPtr = s.mPtr + offset; this.mLength = s.mLength - offset; }
	public this(StringView s, int offset, int length) { this.mPtr = s.mPtr + offset; this.mLength = length; }
	public this(char8[] s, int offset, int length) { this.mPtr = (char8*)s + offset; this.mLength = length; }
	public this(char8* ptr) { this.mPtr = ptr; this.mLength = StringView.CStrLen(ptr); }
	public this(Span<uint8> data) { this.mPtr = (char8*)data.Ptr; this.mLength = data.Length; }
	public this(char8* ptr, int length) {
		this.mPtr = ptr;
		this.mLength = length;
	}

	public int Length {
		get { return this.mLength; }
		set mut { this.mLength = value; }
	}
	public char8* Ptr { get { return this.mPtr; } }
	public Span<char8> RawChars { get { return Span<char8>(this.mPtr, this.mLength); } }
	public bool IsEmpty { get { return this.mLength == 0; } }
	public char8 this[int i] { get { return this.mPtr[i]; } }
	// `view[^1]`, `view[1...3]`
	public char8 this[Index index] { get { return this.mPtr[index.Get(this.mLength)]; } }
	public StringView this[IndexRange range] {
		get {
			int start = range.mStart.Get(this.mLength);
			int end = range.mEnd.Get(this.mLength);
			if (range.mIsClosed) { end++; }
			return this.Substring(start, end - start);
		}
	}

	// The length of a NUL-terminated literal; a string literal (or `null`)
	// used where a StringView is expected is viewed through it.
	public static int CStrLen(char8* p) {
		if (p == null) { return 0; }
		int n = 0;
		while (p[n] != 0) { n = n + 1; }
		return n;
	}

	public static implicit operator StringView(String s) {
		return StringView(s);
	}

	// N40: that of a String of the same text.
	public int GetHashCode() {
		int h = 5381;
		for (int i = 0; i < this.mLength; i++) { h = h * 33 + (int)this.mPtr[i]; }
		return h;
	}
	public bool Equals(StringView other) {
		if (this.mLength != other.mLength) { return false; }
		for (int i = 0; i < this.mLength; i++) {
			if (this.mPtr[i] != other.mPtr[i]) { return false; }
		}
		return true;
	}
	public bool Equals(StringView other, bool ignoreCase) {
		if (!ignoreCase) { return this.Equals(other); }
		if (this.mLength != other.mLength) { return false; }
		for (int i = 0; i < this.mLength; i++) {
			char8 a = this.mPtr[i];
			char8 b = other.mPtr[i];
			if (a >= 'A' && a <= 'Z') { a = (char8)((int)a + 32); }
			if (b >= 'A' && b <= 'Z') { b = (char8)((int)b + 32); }
			if (a != b) { return false; }
		}
		return true;
	}

	// N34: views of a part, and searches. None of them copies.
	public StringView Substring(int pos) {
		Runtime.Assert((uint)pos <= (uint)this.mLength, "Substring: the position is past the end");
		return StringView(this.mPtr + pos, this.mLength - pos);
	}
	public StringView Substring(int pos, int length) {
		Runtime.Assert(pos >= 0 && length >= 0 && pos + length <= this.mLength, "Substring: the range is not in the text");
		return StringView(this.mPtr + pos, length);
	}
	public int IndexOf(char8 c) { return this.IndexOf(c, 0); }
	public int IndexOf(char8 c, int start) {
		for (int i = start; i < this.mLength; i++) {
			if (this.mPtr[i] == c) { return i; }
		}
		return -1;
	}
	public int IndexOf(StringView find) {
		for (int i = 0; i <= this.mLength - find.mLength; i++) {
			if (this.Substring(i, find.mLength).Equals(find)) { return i; }
		}
		return -1;
	}
	public int IndexOf(StringView find, int start) { return this.IndexOf(find, start, false); }
	public int IndexOf(StringView find, bool ignoreCase) { return this.IndexOf(find, 0, ignoreCase); }
	public int IndexOf(StringView find, int start, bool ignoreCase) {
		for (int i = start; i + find.mLength <= this.mLength; i++) {
			if (this.Substring(i, find.mLength).Equals(find, ignoreCase)) { return i; }
		}
		return -1;
	}
	public bool Equals(StringView other, StringComparison how) { return this.Equals(other, ((int)how & 1) != 0); }
	public int LastIndexOf(char8 c) {
		for (int i = this.mLength - 1; i >= 0; i--) {
			if (this.mPtr[i] == c) { return i; }
		}
		return -1;
	}
	public bool Contains(char8 c) { return this.IndexOf(c) >= 0; }
	public bool Contains(StringView find) { return this.IndexOf(find) >= 0; }
	public bool StartsWith(char8 c) { return this.mLength > 0 && this.mPtr[0] == c; }
	public bool EndsWith(char8 c) { return this.mLength > 0 && this.mPtr[this.mLength - 1] == c; }
	public bool StartsWith(StringView other) {
		return this.mLength >= other.mLength && this.Substring(0, other.mLength).Equals(other);
	}
	public bool EndsWith(StringView other) {
		return this.mLength >= other.mLength && this.Substring(this.mLength - other.mLength).Equals(other);
	}
	public bool StartsWith(StringView other, StringComparison how) {
		return this.mLength >= other.mLength && this.Substring(0, other.mLength).Equals(other, ((int)how & 1) != 0);
	}
	public bool EndsWith(StringView other, StringComparison how) {
		return this.mLength >= other.mLength && this.Substring(this.mLength - other.mLength).Equals(other, ((int)how & 1) != 0);
	}
	static bool IsSpace(char8 c) {
		return c == ' ' || (c >= '\t' && c <= '\r');
	}
	public void TrimStart() mut {
		while (this.mLength > 0 && StringView.IsSpace(this.mPtr[0])) {
			this.mPtr = this.mPtr + 1;
			this.mLength = this.mLength - 1;
		}
	}
	public void TrimEnd() mut {
		while (this.mLength > 0 && StringView.IsSpace(this.mPtr[this.mLength - 1])) {
			this.mLength = this.mLength - 1;
		}
	}
	public void Trim() mut {
		this.TrimStart();
		this.TrimEnd();
	}
	/// The parts between the `separator`s, empty ones too, as views:
	/// `for (var part in view.Split(','))`.
	public StringSplitEnumerator Split(char8 separator) { return StringSplitEnumerator(this, separator); }
	public StringSplitEnumerator Split(char8 separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(char8 separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(char8 separator, int count, StringSplitOptions options) { return StringSplitEnumerator(this, separator, count, options); }
	public StringSplitEnumerator Split(StringView separator) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(params char8[] separators) { return StringSplitEnumerator(this, separators); }

	public static bool operator==(StringView a, StringView b) {
		return a.Equals(b);
	}
	public static int operator<=>(StringView a, StringView b) { return String.Compare(a, b, false); }
	public int CompareTo(StringView other) { return String.Compare(this, other, false); }
	public int CompareTo(StringView other, bool ignoreCase) { return String.Compare(this, other, ignoreCase); }
	public static bool operator!=(StringView a, StringView b) {
		return !a.Equals(b);
	}
	public void ToString(String outStr) {
		for (int i = 0; i < this.mLength; i++) {
			outStr.Append(this.mPtr[i]);
		}
	}
}

enum StringSplitOptions { None = 0, RemoveEmptyEntries = 1 }

/// The parts of a text between the separators: one of some characters, or a
/// text. The last of at most `count` parts is all that is left.
struct StringSplitEnumerator : IEnumerator<StringView> {
	StringView mText;
	StringView mWord;
	uint64[4] mSet;
	int mMaxCount;
	int mCount;
	int mPos;
	int mMatchPos;
	int mNext;
	bool mSkipEmpty;

	public this(StringView text, char8 separator) : this(text, separator, 0x7FFFFFFF, StringSplitOptions.None) { }
	public this(StringView text, char8 separator, int count, StringSplitOptions options) {
		this = default;
		mText = text;
		mMaxCount = count;
		mSkipEmpty = options != .None;
		mMatchPos = -1;
		mSet[(int)(uint8)separator >> 6] = (uint64)1 << ((int)(uint8)separator & 63);
	}
	public this(StringView text, StringView separator, int count, StringSplitOptions options) {
		this = default;
		mText = text;
		mWord = separator;
		mMaxCount = count;
		mSkipEmpty = options != .None;
		mMatchPos = -1;
	}
	public this(StringView text, char8[] separators) {
		this = default;
		mText = text;
		mMaxCount = 0x7FFFFFFF;
		mMatchPos = -1;
		for (int i = 0; i < separators.Count; i++) {
			int c = (int)(uint8)separators[i];
			mSet[c >> 6] |= (uint64)1 << (c & 63);
		}
	}
	int Find(int from) {
		if (mWord.mLength > 0) { return mText.IndexOf(mWord, from); }
		for (int i = from; i < mText.mLength; i++) {
			int c = (int)(uint8)mText.mPtr[i];
			if (((mSet[c >> 6] >> (c & 63)) & 1) != 0) { return i; }
		}
		return -1;
	}
	public bool MoveNext() mut {
		if (mCount >= mMaxCount) { return false; }
		while (mNext <= mText.mLength) {
			mPos = mNext;
			int at = mCount + 1 == mMaxCount ? -1 : Find(mPos);
			if (at < 0) {
				mMatchPos = mText.mLength;
				mNext = mMatchPos + 1;
			} else {
				mMatchPos = at;
				mNext = at + (mWord.mLength > 0 ? mWord.mLength : 1);
			}
			if (!mSkipEmpty || mMatchPos > mPos) { mCount++; return true; }
		}
		return false;
	}
	public StringView Current { get { return StringView(mText.mPtr + mPos, mMatchPos - mPos); } }
	public int Pos { get { return mPos; } }
	public int MatchPos { get { return mMatchPos; } }
	public int MatchIndex { get { return mCount - 1; } }
	public bool HasMore { get { return mMatchPos < mText.mLength && (!mSkipEmpty || mText.mLength != 0); } }
	public StringView Remnant {
		get { return mNext < mText.mLength ? mText.Substring(mNext) : StringView(mText.mPtr + mText.mLength, 0); }
	}
	public StringSplitEnumerator GetEnumerator() { return this; }
	public Result<StringView> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(this.Current);
	}
	public void Dispose() { }
}
