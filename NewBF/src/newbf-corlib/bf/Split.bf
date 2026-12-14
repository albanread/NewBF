// NewBF corlib (N40): `text.Split(',')`. A program without the word is compiled
// without this file.
extension String {
	// N40: as upstream, the parts one after another, none of them copied (it
	// was an array of new strings).
	public StringSplitEnumerator Split(char8 separator) { return StringSplitEnumerator(this, separator); }
	public StringSplitEnumerator Split(char8 separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(char8 separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(char8 separator, int count, StringSplitOptions options) { return StringSplitEnumerator(this, separator, count, options); }
	public StringSplitEnumerator Split(StringView separator) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(params char8[] separators) { return StringSplitEnumerator(this, Span<char8>(separators), 0x7FFFFFFF, StringSplitOptions.None); }
	public StringSplitEnumerator Split(Span<char8> separators, StringSplitOptions options) { return StringSplitEnumerator(this, separators, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(Span<char8> separators, int count, StringSplitOptions options = .None) { return StringSplitEnumerator(this, separators, count, options); }
}

extension StringView {
	/// The parts between the `separator`s, empty ones too, as views:
	/// `for (var part in view.Split(','))`.
	public StringSplitEnumerator Split(char8 separator) { return StringSplitEnumerator(this, separator); }
	public StringSplitEnumerator Split(char8 separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(char8 separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(char8 separator, int count, StringSplitOptions options) { return StringSplitEnumerator(this, separator, count, options); }
	public StringSplitEnumerator Split(StringView separator) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, int count) { return StringSplitEnumerator(this, separator, count, StringSplitOptions.None); }
	public StringSplitEnumerator Split(StringView separator, StringSplitOptions options) { return StringSplitEnumerator(this, separator, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(params char8[] separators) { return StringSplitEnumerator(this, Span<char8>(separators), 0x7FFFFFFF, StringSplitOptions.None); }
	public StringSplitEnumerator Split(Span<char8> separators, StringSplitOptions options) { return StringSplitEnumerator(this, separators, 0x7FFFFFFF, options); }
	public StringSplitEnumerator Split(Span<char8> separators, int count, StringSplitOptions options = .None) { return StringSplitEnumerator(this, separators, count, options); }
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
	public this(StringView text, Span<char8> separators, int count, StringSplitOptions options) {
		this = default;
		mText = text;
		mMaxCount = count;
		mSkipEmpty = options != .None;
		mMatchPos = -1;
		for (int i = 0; i < separators.Length; i++) {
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
	public void Reset() mut { mPos = 0; mMatchPos = -1; mNext = 0; mCount = 0; }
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

extension String {
	/// N44: of what a `Split` gives.
	public void Join(StringView separator, StringSplitEnumerator values) {
		var values;
		for (bool more = values.MoveNext(), first = true; more; more = values.MoveNext()) {
			if (!first) { this.Append(separator); }
			first = false;
			this.Append(values.Current);
		}
	}
}
